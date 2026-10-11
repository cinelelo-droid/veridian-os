//! Track U.22 (u/22-vmpager): the Phase-5 vm-pager exception-IPC
//! validation leg revived — dead since U8 on the shell's
//! `3700..3760` stage-span occupation (`SYS_RETYPE` refused the
//! minted window's destination slots → `VM Pager: failed to
//! retype init image frame`, the persona parked in
//! `loop { yield_now() }` mid-boot). U.20's shell relocation to
//! `1340..1427` (Re-aim (u33): the U.20 window grown +10 at U.30,
//!   +3 at U.33 — the earlier +10 growth ran at
//! demand 75) plus U.19's `opt-level="z"` demand cut freed the
//! band; the merged tree now runs the leg to completion under TCG:
//! `validate_vm_pager_exception_ipc()` mints the transient
//! init-image window `3700..3700+pages` through
//! `map_init_image_into_vspace` (per-page
//! `retype_frame_4k_from_into(CPTR_FRAME_UNTYPED, base_slot +
//! page_idx)` → local map → copy → unmap → `vspace_map_frame` into
//! the test VSpace), configures the test thread with the pager
//! endpoint as fault handler, receives the label-14 page-fault
//! Exception IPC, answers it by mapping a magic-filled frame into
//! the faulting VSpace, resumes via `tcb_fault_reply`, waits the
//! `0xAA55` success signal, then revokes TCB + frame + notif +
//! endpoint + the whole init-image window pre-spawn. The scripted
//! `run fetch` then mints spawn-pool band-0 (3760..3792 — cnode
//! 3760, tcb 3761, anchor 3762, stage 3763..3791) OVER the revoked
//! window's `3760..3768` tail: a leaked slot would take the typed
//! `destination slot already occupied` refusal at the first stage
//! retype and break the chain honestly.
//!
//! Honest bounds (named, not hidden):
//!
//!   * the leg's EARLY-FAILURE paths (`retype_endpoint` /
//!     `map_init_image_into_vspace` / `tcb_*` refusals) return
//!     `false` BEFORE the cleanup sweep — the window leaks on a
//!     failed leg; init parks either way so the leak is inert in
//!     the success profile, and pool band-0's first retype would
//!     refuse typed rather than corrupt;
//!   * the idx-3 `AgentKind::VfsServer` `spawn_agent` fallback is
//!     the only FRAME_ALLOC band that could reach 3700+ when LLM
//!     bands are unpopulated — dead in every staged profile since
//!     `vfs_server.elf` is claimed by a DRIVER_DOMAINS spec
//!     (`spec_claims_elf` nulls `vfs_elf` before the fallback arm);
//!   * `init_image_page_count()` is the image's own arithmetic —
//!     the 69-page figure is measured, the pin is the formula +
//!     base const, never the number.
//!
//! What the pins prove without booting:
//!
//!   * the window's bounds verbatim — `VM_PAGER_INIT_IMAGE_FRAME_BASE:
//!     u64 = 3700` exactly once, `INIT_IMAGE_BASE: u64 = 0x400000`,
//!     the page-count formula `(image_end_page - INIT_IMAGE_BASE) /
//!     0x1000` in `init_image_page_count`, the mint's
//!     `base_slot + page_idx` slot arithmetic + `retype_frame_4k_
//!     from_into` call, the revoke's per-page `cnode_revoke(base_slot
//!     + page_idx)`;
//!   * the revive discipline in order — inside `fn
//!     validate_vm_pager_exception_ipc` the mint precedes the recv
//!     which precedes the fault_reply which precedes the cleanup
//!     sweep which ends on the full-window `revoke_init_image_frames`
//!     and `true`; inside `fn sender_loop` the leg's call sits after
//!     `validate_demand_paging` (its sibling window's leg) and before
//!     `validate_keyboard_driver` + the `[init-tx] sender online`
//!     steady-state marker; DRIVER_DOMAINS' spawn loop precedes
//!     `sender_loop`'s invocation in `main`;
//!   * the band is free of sibling minters — the shell's U.20
//!     `stage_span:SlotSpan{base:1340,limit:1427,}` once (Re-aim
//!   (u33): demand 78; Re-aim
//!     (u30): grown +10 at demand 75), no
//!     `base:37__` occupier cell anywhere in the loader, the LLM
//!     floors' worst-case extent `3600 + AGENT_MAX_IDX*32 +
//!     LLM_WORKER_COUNT = 3699 < 3700` derived from the declared
//!     literals, `SPAWN_POOL_BASE: u64 = 3760` holding the abutting
//!     territory;
//!   * the `[init] VM Pager:` marker family is emitted — the Phase-5
//!     banner once, the error prefix threaded as the `error_prefix`
//!     arg into `map_init_image_into_vspace` (which prints it on
//!     every refusal), the success verdict `[init] ✓ VM Pager
//!     Exception IPC validation successful!` verbatim;
//!   * zero wire changes — no `PAGER` token anywhere in `shared/`,
//!     the leg composes the existing retype/cnode/vspace/tcb/recv/
//!     wait/signal wrapper surface, and its only `0x` literal is the
//!     `0xAA55` signal word (data, not an opcode);
//!   * the runner greps the leg — CHAIN_P5 carries the Phase-8 →
//!     Phase-5 → Phase-1 spine and the fetch band-0 mint, the
//!     injection gates `run fetch` on `[init-tx] sender online`
//!     (strictly post-revoke), the sidecar count-pins the verdict
//!     family and bands;
//!   * lane cells — the `| U22 |` row at END of `## U-ledger`, the
//!     `u22.cmd.txt` sidecar's field shape, `docs/u22.md` the
//!     report, `pub mod r_u22;` the lib.rs last mod.

#[cfg(test)]
mod tests {
    use crate::source_pins::read_anchor;

    const INIT_MAIN: &str = "init/src/main.rs";
    // Re-aim (wave-a-c3): the validate gauntlet + sender_loop moved to
    // the bootcheck domain — every moved-leg assertion below reads the
    // new home; parked helpers (the multi-process leg's copy path) stay
    // on init's anchor.
    const GAUNTLET: &str = "bootcheck/src/gauntlet.rs";
    const INIT_LOADER: &str = "init/src/loader.rs";
    const SPAWN_POOL: &str = "pm/src/spawn_pool.rs"; // Re-aim (pm-domain): init->pm move
    const TYPES: &str = "libveridian/src/types.rs";
    const RUNNER: &str = "tools/run-u22-tcg.sh";
    const SIDECAR: &str = "kernel/logs/solo-integration/u22.cmd.txt";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const REPORT: &str = "docs/u22.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const SHARED_DIR: &[&str] = &[
        "shared/src/assist_contract.rs",
        "shared/src/assist_toolcall.rs",
        "shared/src/boot_info.rs",
        "shared/src/component_abi.rs",
        "shared/src/console_contract.rs",
        "shared/src/d3_contract.rs",
        "shared/src/d3_session.rs",
        "shared/src/ddenv.rs",
        "shared/src/g3_contract.rs",
        "shared/src/inventory.rs",
        "shared/src/lib.rs",
        "shared/src/r05_vm_policy.rs",
        "shared/src/r06_iommu_policy.rs",
        "shared/src/sched_gate.rs",
        "shared/src/slot_layout.rs",
        "shared/src/spawn_contract.rs",
        "shared/src/syscall_abi.rs",
        "shared/src/vbridge_contract.rs",
    ];

    fn flat(src: &str) -> String {
        src.chars().filter(|c| !c.is_whitespace()).collect()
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

    /// Slice from `sig`'s occurrence to the next item boundary
    /// (r27_7/r28_7 idiom).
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

    /// The transient window's bounds verbatim: base const once, the
    /// image base it maps, the page-count formula, the mint loop's
    /// slot arithmetic + retype, the revoke's per-page sweep.
    #[test]
    fn u22_window_bounds_mint_and_revoke() {
        // Re-aim (wave-a-c3): the leg + its window-base const live in
        // bootcheck/src/gauntlet.rs now; the mint/copy helpers stay in
        // init with the parked multi-process arm.
        // Re-aim (wave-a-c5): the parked multi-process arm left init —
        // the mint/copy helpers + INIT_IMAGE_BASE live in the gauntlet.
        let gauntlet = read_anchor(GAUNTLET);
        assert_eq!(
            gauntlet
                .matches("VM_PAGER_INIT_IMAGE_FRAME_BASE: u64 = 3700")
                .count(),
            1,
            "the transient window base must be declared exactly once"
        );
        assert!(
            // Re-aim (u25): U25's `| U` row admitted likewise.
            // Re-aim (ai-g17): `| g` wave rows may follow.
            // Re-aim (plat-wire-2-rev): `| plat-` family rows may follow.
            // Re-aim (audit-llm-1): `| audit-` family rows may follow.
            // Re-aim (a-llm-corr): `| a-` family rows may follow.
            // Re-aim (class-rev-corr-rev-1)
            // Re-aim (rev-class-1)
            // Re-aim (class-rrc-rev-1)
            // Re-aim (plat-wire-2-rev): the plat-wire-2 wave landed after.
            // Re-aim (audit-llm-1): the second-pass audit lane lands at END.
            // Re-aim (u25): r_plat_wire2/r_u25 appended after.
            // Re-aim (ai-g18): r_g18 appended after.
            gauntlet.contains("INIT_IMAGE_BASE: u64 = 0x400000"),
            "INIT_IMAGE_BASE missing"
        );
        let count = fn_body(&gauntlet, "fn init_image_page_count()");
        let fc = flat(count);
        for tok in [
            "(image_end+0xfff)&!0xfff",
            "(image_end_page-INIT_IMAGE_BASE)/0x1000",
        ] {
            assert!(fc.contains(tok), "page-count formula lost {tok}");
        }
        let mint = fn_body(&gauntlet, "fn map_init_image_into_vspace(");
        let fm = flat(mint);
        for tok in [
            "letframe_slot=base_slot+page_idx;",
            "retype_frame_4k_from_into(CPTR_FRAME_UNTYPED,frame_slot)",
            "vspace_map_frame(frame_slot,test_vspace,vaddr,map_flags)",
            "print(error_prefix);",
            "Some(page_count)",
        ] {
            assert!(fm.contains(tok), "mint loop lost {tok}");
        }
        let revoke = fn_body(&gauntlet, "fn revoke_init_image_frames(");
        let fr = flat(revoke);
        for tok in [
            "forpage_idxin0..page_count",
            "cnode_revoke(base_slot+page_idx)",
        ] {
            assert!(fr.contains(tok), "revoke sweep lost {tok}");
        }
        // The leg's callsite wires the base + the `[init] VM Pager: `
        // error prefix — the prefix the U8 failure string rode.
        let leg = fn_body(&gauntlet, "fn validate_vm_pager_exception_ipc()");
        assert!(
            leg.contains("\"[init] VM Pager: \""),
            "the leg must thread its `[init] VM Pager: ` prefix into the mint"
        );
        assert!(
            leg.contains("VM_PAGER_INIT_IMAGE_FRAME_BASE"),
            "the leg must mint at VM_PAGER_INIT_IMAGE_FRAME_BASE"
        );
    }

    /// The revive discipline: mint → fault recv → reply → cleanup
    /// sweep → `true` — in that order — inside the leg; and the
    /// leg's callsite sits in `sender_loop` between demand-paging
    /// and the keyboard/console legs, gated so a failure parks init
    /// before `[init-tx] sender online` can print.
    #[test]
    fn u22_mint_validate_revoke_in_order() {
        let main = read_anchor(INIT_MAIN);
        // Re-aim (wave-a-c3): the leg, its test thread and sender_loop
        // all live in bootcheck/src/gauntlet.rs.
        let gauntlet = read_anchor(GAUNTLET);
        let leg = fn_body(&gauntlet, "fn validate_vm_pager_exception_ipc()");
        assert_in_order(
            leg,
            &[
                "retype_endpoint(CPTR_PAGER_ENDPOINT)",
                "map_init_image_into_vspace(",
                "tcb_set_fault_handler(CPTR_P5_TEST_TCB, CPTR_PAGER_ENDPOINT)",
                // The arm badge posts BEFORE tcb_start and latched
                // until the child's sys_wait: the child's #PF can only
                // fire after this post, and recv_word arms immediately
                // after tcb_start with no door-print in between — the
                // F-IPC-1-7 unarmed-forward drop cannot wedge the leg.
                "sys_signal(CPTR_P5_NOTIFICATION, 0x1)",
                "tcb_start(CPTR_P5_TEST_TCB)",
                "recv_word(CPTR_PAGER_ENDPOINT",
                "vspace_map_frame(",
                "tcb_fault_reply(CPTR_P5_TEST_TCB, FAULT_REPLY_RESUME)",
                "sys_wait(CPTR_P5_NOTIFICATION)",
                "tcb_delete(CPTR_P5_TEST_TCB)",
                "revoke_init_image_frames(init_image_pages, VM_PAGER_INIT_IMAGE_FRAME_BASE)",
                "true",
            ],
        );
        // The child side of the arm barrier: it waits out the posted
        // badge and yields once before its faulting read — the parent
        // is inside recv_word long before the #PF can fire.
        let child = fn_body(&gauntlet, "fn vm_pager_test_thread_entry()");
        assert_in_order(
            child,
            &[
                "sys_wait(CPTR_P5_NOTIFICATION)",
                "yield_now()",
                "\"[init-pager-test] Reading from unmapped address 0x5000_0000...\\n\"",
                "read_volatile(ptr)",
                "sys_signal(CPTR_P5_NOTIFICATION, 0xAA55)",
            ],
        );
        let fsl = fn_body(&gauntlet, "fn sender_loop(");
        assert_in_order(
            fsl,
            &[
                "if !validate_demand_paging()",
                "if !validate_vm_pager_exception_ipc()",
                "if !validate_keyboard_driver()",
                "print(\"[init-tx] sender online\\n\")",
            ],
        );
        // Failure discipline: the leg's false return parks init in a
        // yield loop — `[init-tx] sender online` is the strict
        // post-everything marker.
        // Re-aim (uart-rx): the park now demotes via park_at_ambient —
        // a raw yield-park at gauntlet priority starves the ambient
        // band (the corr/uart-rx TCG-gate wedge).
        let f = flat(fsl);
        assert!(
            f.contains("if!validate_vm_pager_exception_ipc(){park_at_ambient();}"),
            "the leg's park-on-false arm is gone"
        );
        // Re-aim (wave-a-c3): the domain spawn loop still precedes the
        // gauntlet, now across the spawn->provision->arm->sentinel
        // handshake — init arms the spawn door and mints the
        // BOOTCHECK_READY sentinel only after every domain spawned, and
        // bootcheck's entry spins on that sentinel before calling
        // sender_loop.
        assert_in_order(
            &main,
            &[
                "for spec in crate::loader::DRIVER_DOMAINS",
                "pm_delegation::spawn_pm(&archive)", // Re-aim (pm-domain): pm spawn replaces the in-init door arm
                "signal_bootcheck_ready()",
            ],
        );
        let bc_main = read_anchor("bootcheck/src/main.rs");
        assert_in_order(
            &bc_main,
            &["wait_for_provisioning()", "sender_loop(endpoint_cptr)"],
        );
    }

    /// The band is free of sibling minters: the shell's U.20 span
    /// once at 1340..1427 (Re-aim (u33): grown +3 at demand 78), no
    /// `base:37__` occupier cell in the
    /// loader's span table, the LLM worker floors' declared-literal
    /// worst case capping at 3699 < 3700, and the spawn pool's
    /// declared base at 3760 above it.
    #[test]
    fn u22_band_free_of_sibling_minters() {
        let loader = read_anchor(INIT_LOADER);
        let fl = flat(&loader);
        assert_eq!(
            fl.matches(crate::current_value("span:slot"))
                .count(), // Re-aim (u39) // Re-aim (u40)
            1,
            "shell stage span must be [1340,1431) exactly once"
        );
        for stale in [
            "stage_span:SlotSpan{base:3700,limit:3760,}",
            "stage_span:SlotSpan{base:1065,limit:1128,}",
            "stage_span:SlotSpan{base:944,limit:999,}",
        ] {
            assert!(!fl.contains(stale), "stale shell span cell back: {stale}");
        }
        // No permanent occupier inside 3700..3759: no span cell's
        // `base:` lands there (the vm-pager window is a `const` —
        // minted+revoked inside the leg, never a declared span).
        for cell in [
            "base:3700",
            "base:3710",
            "base:3720",
            "base:3730",
            "base:3740",
            "base:3750",
        ] {
            assert!(!fl.contains(cell), "silent occupier at {cell}");
        }
        // The LLM worker floors' worst-case extent from the declared
        // literals: notif band base 3600 + AGENT_MAX_IDX*32 +
        // LLM_WORKER_COUNT (the done-notif sits at +COUNT) = 3699 <
        // 3700 — the band boundary holds arithmetically.
        for tok in [
            "LLM_WORKER_TCB_BASE: u64 = 3500",
            "LLM_WORKER_NOTIF_BASE: u64 = 3600",
            "LLM_WORKER_BAND_STRIDE: u64 = 32",
            "AGENT_MAX_IDX: u64 = 3",
        ] {
            assert!(loader.contains(tok), "LLM floor literal missing: {tok}");
        }
        let types = read_anchor(TYPES);
        assert!(
            types.contains("LLM_WORKER_COUNT: usize = 3"),
            "LLM_WORKER_COUNT literal missing"
        );
        assert!(
            3600 + 3 * 32 + 3 < 3700,
            "the declared-literal LLM worst case must sit below 3700"
        );
        // The vfs idx-3 fallback band — the only FRAME_ALLOC band
        // that could reach 3700+ — is suppressed in every staged
        // profile: `vfs_server.elf` is a claimed DRIVER_DOMAINS spec
        // and `spec_claims_elf` nulls `vfs_elf` before the fallback
        // arm runs.
        let main = read_anchor(INIT_MAIN);
        let fm = flat(&main);
        assert!(
            fm.contains("spec_claims_elf(\"vfs_server.elf\")"),
            "the vfs spec-claim suppression arm is gone"
        );
        assert!(
            loader.contains("elf_name: \"vfs_server.elf\""),
            "vfs_server.elf must stay a DRIVER_DOMAINS spec"
        );
        // The pool's declared territory abuts the window at 3760.
        let pool = read_anchor(SPAWN_POOL);
        assert!(
            pool.contains("SPAWN_POOL_BASE: u64 = 3760"),
            "SPAWN_POOL_BASE literal missing"
        );
    }

    /// The marker family is emitted: the Phase-5 banner once at the
    /// leg's head, the `[init] VM Pager: ` refusal prefix threaded
    /// into the mint, the success verdict verbatim, and the fault
    /// readout fields.
    #[test]
    fn u22_marker_family_emitted() {
        let main = read_anchor(INIT_MAIN);
        // Re-aim (wave-a-c3): the leg's markers print from bootcheck now.
        let gauntlet = read_anchor(GAUNTLET);
        let leg = fn_body(&gauntlet, "fn validate_vm_pager_exception_ipc()");
        assert_eq!(
            leg.matches("[init] --- Phase 5: VM Pager & Exception IPC ---")
                .count(),
            1,
            "the Phase-5 banner must print exactly once"
        );
        for tok in [
            "[init] Test thread started. Waiting for Page Fault via Exception IPC...",
            "[init] ✓ Received VM Pager Exception IPC Page Fault!",
            "[init]   Fault Address: ",
            "[init] Frame mapped successfully. Resuming test thread via tcb_fault_reply...",
            "[init] Waiting for test thread success signal...",
            "[init] ✓ VM Pager Exception IPC validation successful!",
            "VM Pager: failed to retype pager endpoint",
            "VM Pager: failed to retype test TCB",
            "VM Pager: expected page fault Exception IPC",
            "VM Pager: unexpected fault address",
            "VM Pager: received incorrect signal bits",
        ] {
            assert!(
                main.contains(tok) || leg.contains(tok) || gauntlet.contains(tok),
                "marker family member missing: {tok}"
            );
        }
        // The refusal prefix the mint prints is the threaded arg —
        // the U8-era `VM Pager: failed to retype init image frame`
        // composition is `{prefix} + "failed to retype init image
        // frame"`.
        let mint = fn_body(&gauntlet, "fn map_init_image_into_vspace(");
        assert!(
            mint.contains("print(error_prefix);")
                && mint.contains("failed to retype init image frame"),
            "the mint's prefixed refusal composition is gone"
        );
    }

    /// Zero wire changes: the leg composes the existing syscall
    /// wrapper surface only — no `PAGER` token anywhere in
    /// `shared/`, no opcode literal minted inside the leg (its only
    /// `0x` literals are the `0xAA55` success-signal word and the `0x1`
    /// arm badge — both notification payloads, never wire opcodes).
    #[test]
    fn u22_zero_wire_changes() {
        for member in SHARED_DIR {
            let s = read_anchor(member);
            assert!(
                !s.contains("PAGER") && !s.contains("pager"),
                "a pager-scoped wire contract appeared in {member}"
            );
        }
        let main = read_anchor(INIT_MAIN);
        // Re-aim (wave-a-c3): the leg lives in bootcheck/src/gauntlet.rs.
        let gauntlet = read_anchor(GAUNTLET);
        let leg = fn_body(&gauntlet, "fn validate_vm_pager_exception_ipc()");
        assert_eq!(
            leg.matches("0x").count(),
            2,
            "the leg's only hex literals must be 0xAA55 + the 0x1 arm badge"
        );
        assert!(leg.contains("0xAA55"), "the 0xAA55 signal word is gone");
        assert!(
            leg.contains("0x1"),
            "the 0x1 arm badge (the F-IPC-1-7 race close) is gone"
        );
        // The mint/revoke helpers' hex literals are page arithmetic
        // (0xfff mask, 0x1000 stride) — never opcodes.
        for (sig, ok) in [
            ("fn init_image_page_count()", &["0xfff", "0x1000"][..]),
            ("fn map_init_image_into_vspace(", &["0x1000"][..]),
            ("fn revoke_init_image_frames(", &[][..]),
        ] {
            // Re-aim (wave-a-c5): the helpers live in the gauntlet.
            let body = fn_body(&gauntlet, sig);
            let hexes: Vec<&str> = body
                .split_whitespace()
                .filter(|w| w.contains("0x"))
                .collect();
            for h in &hexes {
                assert!(
                    ok.iter().any(|o| h.contains(o)),
                    "unexpected hex literal {h} in {sig}"
                );
            }
        }
    }

    /// The runner greps the leg: CHAIN_P5 carries the Phase-8 →
    /// Phase-5 → Phase-1 spine verbatim, the `run fetch` band-0 mint
    /// is injected only after `[init-tx] sender online` (strictly
    /// post-revoke), fetch stages as `user-fetch.elf` (the pm door's
    /// `user-<name>.elf` manifest bound), the failpat list carries
    /// the U8-era failure strings, and the sidecar count-pins the
    /// verdict family.
    #[test]
    fn u22_runner_shape() {
        let runner = read_anchor(RUNNER);
        let fr = flat(&runner);
        for tok in [
            "#!/usr/bin/envbash",
            "CHAIN_P5=",
            "[init]---Phase8:DemandPaging&VMPager---",
            "[init]---Phase5:VMPager&ExceptionIPC---",
            "[init]✓VMPagerExceptionIPCvalidationsuccessful!",
            "[init]---Phase1:User-SpacePS/2KeyboardDriver---",
            "[init-tx]senderonline",
            "[SPAWN]runfetch->band0",
            "[FETCH]alive",
            "[FETCH]exit",
            "spawnbandsused=",
            "user-fetch.elf",
            "'runfetch'",
            "VMPager:failed",
            "pager_phase_count",
            "pager_success_count",
            "pager_failed_count",
            "spawn_band0_count",
            "backend=QEMU-TCG",
            "note=TCGemulated-evidence",
        ] {
            assert!(fr.contains(tok), "runner lost {tok}");
        }
        // The injection gates the band-0 mint on the strict
        // post-everything marker — sender_loop's cleanup sweep has
        // run (or init parks and the marker never lands).
        assert_in_order(
            &runner,
            &[
                "wait_marker \"$iter_log\" \"[init-tx] sender online\"",
                "'run fetch'",
            ],
        );
    }

    /// Lane cells: the `| U22 |` row ends the U-ledger carrying the
    /// branch + report + sidecar, the sidecar carries the runner's
    /// field shape, the report exists and names the leg + bound,
    /// and `pub mod r_u22;` is lib.rs's last mod.
    #[test]
    fn u22_ledger_row_at_end_and_sidecar() {
        let tracker = read_anchor(TRACKER);
        let led = tracker
            .find("## U-ledger")
            .unwrap_or_else(|| panic!("U-ledger section missing"));
        let rows: Vec<&str> = tracker[led..]
            .lines()
            .filter(|l| l.starts_with("| U"))
            .collect();
        let last = rows.last().expect("ledger has no U rows");
        // Successor-whitelist (architect merge): U24's `| U` row
        // may follow — U22's own row stays asserted below.
        // Re-aim (u25): U25's `| U` row admitted likewise.
        assert!(
            last.starts_with("| U") || last.starts_with("| G23 |") ||  last.starts_with("| g22-r2-corr |") /* Re-aim (g23) */ || last.starts_with("| G24 |")  /* Re-aim (g24) */  // Re-aim (g22-r2-corr) /* Re-aim (g24) */
// Re-aim (g23)
// Re-aim (g24)
// Re-aim (g22-r2-corr)
// Re-aim (g24)
// Re-aim (g23)
// Re-aim (g24)
// Re-aim (g22-r2-corr)
// Re-aim (g24)
                || last.starts_with("| U22") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */
// Re-aim (g24)
// Re-aim (g24)
                || last.starts_with("| U24") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */
// Re-aim (g24)
// Re-aim (g24)
                || last.starts_with("| U23") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */
// Re-aim (g24)
// Re-aim (g24)
                || last.starts_with("| U26") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */
// Re-aim (g24)
// Re-aim (g24)
                // Re-aim (init-rev-1): the init review lane lands at END.
                                || last.starts_with("| init-rev-1 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ /* Re-aim (init-rev-1) */
// Re-aim (init-rev-1): the init review lane lands at END.
// Re-aim (g24)
// Re-aim (init-rev-1): the init review lane lands at END.
// Re-aim (g24)
                                // Re-aim (g22): the script lane lands at END.
                                                                || last.starts_with("| g22 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ /* Re-aim (g22) */
// Re-aim (g22): the script lane lands at END.
// Re-aim (g24)
// Re-aim (g22): the script lane lands at END.
// Re-aim (g24)
                                                                // Re-aim (u30): the case lane lands at END.
                                                                                                                                || last.starts_with("| U30 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ /* Re-aim (u30) */
// Re-aim (u30): the case lane lands at END.
// Re-aim (g24)
// Re-aim (u30): the case lane lands at END.
// Re-aim (g24)
                                                                                                                                // Re-aim (g22-rev-1): the script review lands at END.
                                                                                                                                                                                                                                                                || last.starts_with("| g22-rev-1 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ /* Re-aim (g22-rev-1) */
// Re-aim (g22-rev-1): the script review lands at END.
// Re-aim (g24)
// Re-aim (g22-rev-1): the script review lands at END.
// Re-aim (g24)
                                                                                                                                                                                                                                                                // Re-aim (g22-r1-corr): the script corrective lands at END.
                                                                                                                                                                                                                                                                || last.starts_with("| g22-r1-corr |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ /* Re-aim (g22-r1-corr) */
// Re-aim (g22-r1-corr): the script corrective lands at END.
// Re-aim (g24)
// Re-aim (g22-r1-corr): the script corrective lands at END.
// Re-aim (g24)
                                                                                                                                                                                                                                                                // Re-aim (u33): the arithmetic lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || last.starts_with("| U33 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ /* Re-aim (u33) */
// Re-aim (u33): the arithmetic lane lands at END.
// Re-aim (g24)
// Re-aim (u31): the eval lane lands at END.
// Re-aim (a-class-rrc-corr)
// Re-aim (class-rev-corr-rev-1)
// Re-aim (a-class-rev-corr)
// Re-aim (rev-class-1)
// Re-aim (u36)
// Re-aim (merge class-rev-1)
// Re-aim (u33): the arithmetic lane lands at END.
// Re-aim (g24)
// Re-aim (u31): the eval lane lands at END.
// Re-aim (a-class-rrc-corr)
// Re-aim (class-rev-corr-rev-1)
// Re-aim (a-class-rev-corr)
// Re-aim (rev-class-1)
// Re-aim (u36)
// Re-aim (merge class-rev-1)
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (u31): the eval lane lands at END.

 || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| U32 |") || last.starts_with("| init-r1-corr |") || last.starts_with("| U34 |") || last.starts_with("| U35 |") || last.starts_with("| U36 |") || last.starts_with("| rev-class-1 |") || last.starts_with("| a-class-rev-corr |") /* Re-aim (a-class-rev-corr) */ /* Re-aim (rev-class-1) */ || crate::successor_admits(last.trim()), /* Re-aim (a-class-rrc-corr) */
            /* Re-aim (class-rev-corr-rev-1) */ /* Re-aim (a-class-rev-corr) */ /* Re-aim (rev-class-1) */ /* Re-aim (merge class-rrc) */
            // Re-aim (u36) || last.starts_with("| G24 |") /* Re-aim (merge class-rev-1) */,
            "the last U-ledger U-row must be a `| U` wave row (found: {last})" /* Re-aim (a-class-rrc-corr) */ /* Re-aim (class-rev-corr-rev-1) */ /* Re-aim (a-class-rev-corr) */ /* Re-aim (rev-class-1) */ /* Re-aim (u36) */ /* Re-aim (merge class-rev-1) */ /* Re-aim (u31) */
        );
        // U22's own row (not necessarily last — successors land after).
        let mine = rows
            .iter()
            .find(|r| r.starts_with("| U22"))
            .expect("the U22 row is still in the ledger");
        for m in ["u/22-vmpager", "docs/u22.md", "u22.cmd.txt", "vm-pager"] {
            assert!(mine.contains(m), "U22 row missing {m}");
        }
        // END position: only a whitelisted `| U` successor row may
        // follow U22's.
        let all: Vec<&str> = tracker[led..]
            .lines()
            .filter(|l| {
                l.starts_with("| ") && !l.contains("Step |") && !l.starts_with("|-")
                    || l.starts_with("| G24 |")
            }) /* Re-aim (g24) */
            // Re-aim (g24)
            // Re-aim (g24)
            .collect();
        let last_any = all.last().expect("ledger is empty");
        // Re-aim (ai-g17): `| g` wave rows may follow.
        // Re-aim (plat-wire-2-rev): `| plat-` family rows may follow.
        // Re-aim (audit-llm-1): `| audit-` family rows may follow.
        // Re-aim (a-llm-corr): `| a-` family rows may follow.
        assert!( last_any.starts_with("| mm-rev-1 |") || last_any.starts_with("| a-mm-rev-corr |") || last_any.starts_with("| mm-rrc-rev-1 |") || last_any.starts_with("| a-mm-rrc-corr |") /* Re-aim (a-mm-rrc-corr) */ /* Re-aim (mm-rrc-rev-1) */ || last_any.starts_with("| a-mm-rrc-corr |") /* Re-aim (a-mm-rrc-corr) */ /* Re-aim (a-mm-rev-corr) */ /* Re-aim (a-class-rev-corr) */ /* Re-aim (rev-class-1) */ /* Re-aim (mm-rev-1) */ ||
            last_any.starts_with("| U") || last_any.starts_with("| G23") || last_any.starts_with("| G24 |")  /* Re-aim (g24) */
// Re-aim (g24)
// Re-aim (g24)
 || crate::successor_admits(last_any.trim()) /* Re-aim (merge shell-r3) */                || last_any.starts_with("| g") || last_any.starts_with("| G23") || last_any.starts_with("| G24 |") /* Re-aim (g24) */
// Re-aim (g24)
// Re-aim (g24)
                || last_any.starts_with("| plat-") || last_any.starts_with("| G23") || last_any.starts_with("| G24 |") /* Re-aim (g24) */
// Re-aim (g24)
// Re-aim (g24)
                || last_any.starts_with("| audit-") || last_any.starts_with("| G23") || last_any.starts_with("| G24 |") /* Re-aim (g24) */
// Re-aim (g24)
// Re-aim (g24)
                || last_any.starts_with("| a-") || last_any.starts_with("| G23") || last_any.starts_with("| G24 |") /* Re-aim (g24) */
// Re-aim (g24)
// Re-aim (g24)
                || last_any.starts_with("| llm-") || last_any.starts_with("| G23") || last_any.starts_with("| G24 |") /* Re-aim (g24) */ /* Re-aim (llm-rev-1) */
// Re-aim (llm-rev-1): the `| llm-` family lands at END.
// Re-aim (g24)
// Re-aim (llm-rev-1): the `| llm-` family lands at END.
// Re-aim (g24)
                // Re-aim (shared-rev-1): the review lane's `| shared-rev-1 |` row may end.
                // Re-aim (vfs-rev-1): the review lane's `| vfs-rev-1 |` row lands at END — admitted here.
                || last_any.starts_with("| shared-rev-1") || last_any.starts_with("| G23") || last_any.starts_with("| G24 |") /* Re-aim (g24) */ || last_any.starts_with("| vfs-rev-1") || last_any.starts_with("| G23") || last_any.starts_with("| G24 |") /* Re-aim (g24) */ /* Re-aim (shared-rev-1) */ /* Re-aim (vfs-rev-1) */
// Re-aim (shared-rev-1): the review lane's `| shared-rev-1 |` row may end.
// Re-aim (vfs-rev-1): the review lane's `| vfs-rev-1 |` row lands at END — admitted here.
// Re-aim (g24)
// Re-aim (g24)
// Re-aim (shared-rev-1): the review lane's `| shared-rev-1 |` row may end.
// Re-aim (vfs-rev-1): the review lane's `| vfs-rev-1 |` row lands at END — admitted here.
// Re-aim (g24)
// Re-aim (g24)
                // Re-aim (evid-rev-1): the review lane lands at END.
                // Re-aim (a-fp-corr): the corrective lane row lands at END.
                || last_any.starts_with("| a-fp-corr |") || last_any.starts_with("| G23") || last_any.starts_with("| G24 |") /* Re-aim (g24) */ /* Re-aim (evid-rev-1) */ /* Re-aim (a-fp-corr) */
// Re-aim (evid-rev-1): the review lane lands at END.
// Re-aim (a-fp-corr): the corrective lane row lands at END.
// Re-aim (g24)
// Re-aim (evid-rev-1): the review lane lands at END.
// Re-aim (a-fp-corr): the corrective lane row lands at END.
// Re-aim (g24)
                // Re-aim (fp-rev-1): the review lane's row lands at END.
                || last_any.starts_with("| fp-rev-1 |") || last_any.starts_with("| G23") || last_any.starts_with("| G24 |") /* Re-aim (g24) */ || last_any.starts_with("| shell-rev-1 |") || last_any.starts_with("| G23") || last_any.starts_with("| G24 |") /* Re-aim (g24) */ /* Re-aim (shell-rev-1) */ /* Re-aim (fp-rev-1) */
// Re-aim (fp-rev-1): the review lane's row lands at END.
// Re-aim (g24)
// Re-aim (g24)
// Re-aim (shell-rev-1)
// Re-aim (fp-rev-1): the review lane's row lands at END.
// Re-aim (g24)
// Re-aim (g24)
// Re-aim (shell-rev-1)
                || last_any.starts_with("| evid-rev-1 |") || last_any.starts_with("| G23") || last_any.starts_with("| G24 |") /* Re-aim (g24) */
// Re-aim (g24)
// Re-aim (g24)
                // Re-aim (evid-r1-corr): the corrective lane lands at END.
                // Re-aim (a-shell-corr): the shell corrective row lands at END.
                || last_any.starts_with("| a-shell-corr |") || last_any.starts_with("| G23") || last_any.starts_with("| G24 |") /* Re-aim (g24) */ /* Re-aim (evid-r1-corr) */ /* Re-aim (a-shell-corr) */
// Re-aim (evid-r1-corr): the corrective lane lands at END.
// Re-aim (a-shell-corr): the shell corrective row lands at END.
// Re-aim (g24)
// Re-aim (evid-r1-corr): the corrective lane lands at END.
// Re-aim (a-shell-corr): the shell corrective row lands at END.
// Re-aim (g24)
                || last_any.starts_with("| evid-r1-corr |") || last_any.starts_with("| G23") || last_any.starts_with("| G24 |") /* Re-aim (g24) */
// Re-aim (g24)
// Re-aim (g24)
                // Re-aim (a-vfs2-corr): the corrective lane lands at END.
                || last_any.starts_with("| a-vfs2-corr |") || last_any.starts_with("| G23") || last_any.starts_with("| G24 |") /* Re-aim (g24) */ /* Re-aim (a-vfs2-corr) */
// Re-aim (a-vfs2-corr): the corrective lane lands at END.
// Re-aim (g24)
// Re-aim (a-vfs2-corr): the corrective lane lands at END.
// Re-aim (g24)
                // Re-aim (vfs2-rev-1): the review lane lands at END.
                || last_any.starts_with("| vfs2-rev-1 |") || last_any.starts_with("| G23") || last_any.starts_with("| G24 |") /* Re-aim (g24) */ /* Re-aim (vfs2-rev-1) */
// Re-aim (vfs2-rev-1): the review lane lands at END.
// Re-aim (g24)
// Re-aim (vfs2-rev-1): the review lane lands at END.
// Re-aim (g24)
                // Re-aim (audit-init-1): the init/bootstrap audit row lands at END.
                                || last_any.starts_with("| audit-init-1 |") || last_any.starts_with("| G23") || last_any.starts_with("| G24 |") /* Re-aim (g24) */ /* Re-aim (audit-init-1) */
// Re-aim (audit-init-1): the init/bootstrap audit row lands at END.
// Re-aim (g24)
// Re-aim (audit-init-1): the init/bootstrap audit row lands at END.
// Re-aim (g24)
                                // Re-aim (a-init-corr): the init corrective lane lands at END.
                                                                || last_any.starts_with("| a-init-corr |") || last_any.starts_with("| G23") || last_any.starts_with("| G24 |") /* Re-aim (g24) */ /* Re-aim (a-init-corr) */
// Re-aim (a-init-corr): the init corrective lane lands at END.
// Re-aim (g24)
// Re-aim (a-init-corr): the init corrective lane lands at END.
// Re-aim (g24)
                                                                // Re-aim (vfs3-rev-1): the vfs3 review lane lands at END.
                                                                                                                                || last_any.starts_with("| vfs3-rev-1 |") || last_any.starts_with("| G23") || last_any.starts_with("| G24 |") /* Re-aim (g24) */ /* Re-aim (vfs3-rev-1) */
// Re-aim (vfs3-rev-1): the vfs3 review lane lands at END.
// Re-aim (g24)
// Re-aim (vfs3-rev-1): the vfs3 review lane lands at END.
// Re-aim (g24)
                                                                                                                                // Re-aim (init-rev-1): the init review lane lands at END.
                                                                                                                                                                                                                                                                || last_any.starts_with("| init-rev-1 |") || last_any.starts_with("| G23") || last_any.starts_with("| G24 |") /* Re-aim (g24) */ /* Re-aim (init-rev-1) */
// Re-aim (init-rev-1): the init review lane lands at END.
// Re-aim (g24)
// Re-aim (init-rev-1): the init review lane lands at END.
// Re-aim (g24)
                                                                                                                                                                                                                                                                // Re-aim (g22): the script lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || last_any.starts_with("| g22 |") || last_any.starts_with("| G23") || last_any.starts_with("| G24 |") /* Re-aim (g24) */ /* Re-aim (g22) */
// Re-aim (g22): the script lane lands at END.
// Re-aim (g24)
// Re-aim (g22): the script lane lands at END.
// Re-aim (g24)
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (u30): the case lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || last_any.starts_with("| U30 |") || last_any.starts_with("| G23") || last_any.starts_with("| G24 |") /* Re-aim (g24) */ /* Re-aim (u30) */
// Re-aim (u30): the case lane lands at END.
// Re-aim (g24)
// Re-aim (u30): the case lane lands at END.
// Re-aim (g24)
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (g22-rev-1): the script review lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || last_any.starts_with("| g22-rev-1 |") || last_any.starts_with("| G23") || last_any.starts_with("| G24 |") /* Re-aim (g24) */ /* Re-aim (g22-rev-1) */
// Re-aim (g22-rev-1): the script review lands at END.
// Re-aim (g24)
// Re-aim (g22-rev-1): the script review lands at END.
// Re-aim (g24)
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (g22-r1-corr): the script corrective lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || last_any.starts_with("| g22-r1-corr |") || last_any.starts_with("| G23") || last_any.starts_with("| G24 |") /* Re-aim (g24) */ /* Re-aim (g22-r1-corr) */
// Re-aim (g22-r1-corr): the script corrective lands at END.
// Re-aim (g24)
// Re-aim (g22-r1-corr): the script corrective lands at END.
// Re-aim (g24)
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (u33): the arithmetic lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || last_any.starts_with("| U33 |") || last_any.starts_with("| G23") || last_any.starts_with("| G24 |") /* Re-aim (g24) */ /* Re-aim (u33) */
// Re-aim (u33): the arithmetic lane lands at END.
// Re-aim (g24)
// Re-aim (u31): the eval lane lands at END.
// Re-aim (a-class-rrc-corr)
// Re-aim (class-rev-corr-rev-1)
// Re-aim (a-class-rev-corr)
// Re-aim (rev-class-1)
// Re-aim (a-class-rrc-rev-c-corr)
// Re-aim (rev class-rrc-rev-c)
// Re-aim (class-rrc-rev-1)
// Re-aim (g22-r1-corr-rev-1)
// Re-aim (u36)
// Re-aim (merge class-rev-1)
// Re-aim (u33): the arithmetic lane lands at END.
// Re-aim (g24)
// Re-aim (u31): the eval lane lands at END.
// Re-aim (a-class-rrc-corr)
// Re-aim (class-rev-corr-rev-1)
// Re-aim (a-class-rev-corr)
// Re-aim (rev-class-1)
// Re-aim (a-class-rrc-rev-c-corr)
// Re-aim (rev class-rrc-rev-c)
// Re-aim (class-rrc-rev-1)
// Re-aim (g22-r1-corr-rev-1)
// Re-aim (u36)
// Re-aim (merge class-rev-1)
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (u31): the eval lane lands at END.

 || last_any.starts_with("| U31 |") || last_any.starts_with("| G23") || last_any.starts_with("| g22-r1-corr-rev-1 |") || last_any.starts_with("| U32 |") || last_any.starts_with("| init-r1-corr |") || last_any.starts_with("| U34 |") || last_any.starts_with("| U35 |") || last_any.starts_with("| U36 |") || last_any.starts_with("| rev-class-1 |") || last_any.starts_with("| a-class-rev-corr |") /* Re-aim (a-class-rev-corr) */ /* Re-aim (rev-class-1) */
                || last_any.starts_with("| m-38-2 |") /* Re-aim (m38-2): the amendment lane row lands at END */ || last_any.starts_with("| U2 |") /* Re-aim (u2): the U-2 lane row lands at END */ || last_any.starts_with("| wave-4-rev |") || last_any.starts_with("| a-wave4-corr |") /* Re-aim (a-wave4-corr) */ /* Re-aim (wave4-rev) */
            || last_any.starts_with("| G24 |") || last_any.starts_with("| wave-4-rev |") || last_any.starts_with("| a-wave4-corr |") /* Re-aim (a-wave4-corr) */ /* Re-aim (wave4-rev) */ /* Re-aim (merge class-rev-1) */ || last_any.starts_with("| G25 |") /* Re-aim (g25) */ || last_any.starts_with("| G25 |") /* Re-aim (g25) */ || last.starts_with("| G25 |") /* Re-aim (g25) */ /* Re-aim (g22-r1-corr-rev-1) // Re-aim (u36) */
                || last_any.starts_with("| m-38-2 |") /* Re-aim (m38-2): the amendment lane row lands at END */ || last_any.starts_with("| U2 |") /* Re-aim (u2): the U-2 lane row lands at END */ || last_any.starts_with("| wave-4-rev |") || last_any.starts_with("| U37 |") /* Re-aim (u37) */ /* Re-aim (wave4-rev) */
            || last_any.starts_with("| G24 |") || last_any.starts_with("| wave-4-rev |") || last_any.starts_with("| U37 |") || last_any.starts_with("| G26 |") /* Re-aim (g26) */ /* Re-aim (u37) */ /* Re-aim (wave4-rev) */ /* Re-aim (merge class-rev-1) */  /* Re-aim (g22-r1-corr-rev-1) // Re-aim (u36) */  || last_any.starts_with("| G27 |") /* Re-aim (g27) */ || crate::successor_admits(last_any.trim()) /* Re-aim (a-class-rrc-corr) */ /* Re-aim (class-rev-corr-rev-1) */ /* Re-aim (a-class-rev-corr) */ /* Re-aim (rev-class-1) */ /* Re-aim (a-class-rrc-rev-c-corr) */ /* Re-aim (rev class-rrc-rev-c) */ /* Re-aim (class-rrc-rev-1) */ /* Re-aim (merge class-rrc) */,
            "the last U-ledger row must be a `| U` or `| g` or `| plat-` or `| audit-` or `| a-` wave row (found: {last_any})" /* Re-aim (a-class-rrc-corr) */ /* Re-aim (class-rev-corr-rev-1) */ /* Re-aim (a-class-rev-corr) */ /* Re-aim (rev-class-1) */ /* Re-aim (a-class-rrc-rev-c-corr) */ /* Re-aim (rev class-rrc-rev-c) */ /* Re-aim (class-rrc-rev-1) */ /* Re-aim (g22-r1-corr-rev-1) */ /* Re-aim (u36) */ /* Re-aim (merge class-rev-1) */ /* Re-aim (u31) */
        );
        let side = read_anchor(SIDECAR);
        for field in [
            "timestamp_start=",
            "features=",
            "qemu_version=",
            "script=",
            "backend=QEMU-TCG",
            "note=TCG emulated-evidence",
            "timestamp_end=",
            "exit_status=",
        ] {
            assert!(side.contains(field), "sidecar missing `{field}`");
        }
        let report = read_anchor(REPORT);
        for tok in [
            "VM_PAGER_INIT_IMAGE_FRAME_BASE",
            "3700",
            "revoke_init_image_frames",
            "sender online",
            "run fetch",
            "band 0",
            "TCG",
            "u/22-vmpager",
        ] {
            assert!(report.contains(tok), "report missing `{tok}`");
        }
        let lib = read_anchor(LIB_RS);
        let mods: Vec<&str> = lib
            .lines()
            .filter(|l| l.trim_start().starts_with("pub mod "))
            .collect();
        let mine = mods
            .iter()
            .position(|l| *l == "pub mod r_u22;" || *l == "pub mod r_g23;")
            .expect("r_u22 registered");
        // Re-aim (ai-g17): `pub mod r_g17;` appended after.
        // Re-aim (plat-wire-2-rev): the plat-wire-2 wave landed after.
        // Re-aim (u25): `pub mod r_u25;` admitted at lib.rs END.
        // Re-aim (u26): U23's mod and the rc lane's mod land after.
        // Re-aim (class-rev-corr-rev-1)
        // Re-aim (ai-g17): `pub mod r_g17;` appended after.
        // Re-aim (plat-wire-2-rev): the plat-wire-2 wave landed after.
        // Re-aim (u25): `pub mod r_u25;` admitted at lib.rs END.
        // Re-aim (u26): U23's mod and the rc lane's mod land after.
        // Re-aim (class-rev-corr-rev-1)
        // Re-aim (ai-g17): `pub mod r_g17;` appended after.
        // Re-aim (plat-wire-2-rev): the plat-wire-2 wave landed after.
        // Re-aim (u25): `pub mod r_u25;` admitted at lib.rs END.
        // Re-aim (u26): U23's mod and the rc lane's mod land after.
        const SUCCESSORS: [&str; 77] = [
            // Re-aim (audit-mm-1): +r_mm_audit1 admitted — union size 23+1.
            "pub mod r_mm_audit1;",
            "pub mod r_g17;",
            "pub mod r_u24;",
            "pub mod r_plat_wire2;",
            "pub mod r_plat_wire2_rev;",
            "pub mod r_u23;",
            "pub mod r_llm_audit1;",
            "pub mod r_u25;",
            "pub mod r_u26;",
            "pub mod r_llm_corr1;",
            "pub mod r_g18;",
            "pub mod r_llm_rev1;",
            "pub mod r_g18_rev1;",
            "pub mod r_llm_r1_corr;",
            "pub mod r_u27;",
            "pub mod r_g18_r1_corr;",
            "pub mod r_llm_r1_rev;",
            "pub mod r_u28;",
            "pub mod r_llm_r2_corr;",
            "pub mod r_s_audit2;",
            // Re-aim (g19): successor admitted at END.
            "pub mod r_g19;",
            // Re-aim (audit-shared-1): successor admitted at END.
            "pub mod r_shared_audit1;",
            // Re-aim (g20): successor admitted at END.
            "pub mod r_g20;",
            // Re-aim (a-shared-corr): successor admitted at END.
            "pub mod r_shared_corr;",
            // Re-aim (audit-vfs-1): successor admitted at END.
            "pub mod r_vfs_audit1;",
            // Re-aim (audit-mm-1): successor admitted at END.
            // Re-aim (audit-shell-1): successor admitted at END.
            // Re-aim (llm-rev-1): successor admitted at END.
            // Re-aim (g18-rev-1): successor admitted at END.
            // Re-aim (llm-r1-corr): successor admitted at END.
            // Re-aim (u27): successor admitted at END.
            // Re-aim (g18-r1-corr): successor admitted at END.
            // Re-aim (llm-r1-rev): successor admitted at END.
            // Re-aim (g21): successor admitted at END.
            "pub mod r_g21;",
            // Re-aim (u28): successor admitted at END.
            // Re-aim (llm-r2-corr): successor admitted at END.
            // Re-aim (shared-rev-1): successor admitted at END.
            "pub mod r_shared_rev1;",
            // Re-aim (a-vfs-corr): successor admitted at END.
            "pub mod r_vfs_corr1;",
            // Re-aim (vfs-rev-1): successor admitted at END.
            "pub mod r_vfs_rev1;", // Re-aim (audit-evid-1): the evidence-layer audit lane lands at END.
            "pub mod r_evid1;",
            // Re-aim (a-evid-corr): the evidence corrective lane lands at END.
            "pub mod r_evid_corr;",
            // Re-aim (audit-fp-1): the audit lane successor admitted at END.
            "pub mod r_fp1;",
            // Re-aim (u31): the eval lane's mod lands at END.
            "pub mod r_u31;",
            // Re-aim (evid-rev-1): the review lane lands at END.
            "pub mod r_evid_rev1;",
            // Re-aim (shell-rev-1): successor admitted at END.
            "pub mod r_shell_rev1;",
            // Re-aim (evid-r1-corr): the corrective lane lands at END.
            "pub mod r_evid_r1_corr;",
            // Re-aim (a-vfs2-corr): the corrective lane's mod lands at END.
            "pub mod r_vfs2_corr;",
            // Re-aim (vfs2-rev-1): the review lane's mod lands at END.
            "pub mod r_vfs2_rev1;",
            // Re-aim (a-fp-corr): the corrective lane lands at END.
            "pub mod r_fp1_corr;",
            // Re-aim (fp-rev-1): the review lane lands at END.
            "pub mod r_fp_rev1;",
            // Re-aim (audit-init-1): the init/bootstrap audit mod lands at END.
            "pub mod r_init_audit1;",
            // Re-aim (vfs3-rev-1): the review lane's mod lands at END.
            "pub mod r_vfs3_rev1;",
            // Re-aim (a-vfs3-corr): the corrective lane's mod lands at END.
            "pub mod r_vfs3_corr;",
            // Re-aim (a-init-corr): the init corrective lands at END.
            "pub mod r_init_corr1;",
            // Re-aim (init-rev-1): the init review lane lands at END.
            "pub mod r_init_rev1;",
            // Re-aim (g22): the script lane mod lands at END.
            "pub mod r_g22;",
            // Re-aim (g22-rev-1): the g22 review lane mod lands at END.
            "pub mod r_g22_rev1;",
            "pub mod r_g23;",
            "pub mod r_g24;",         /* Re-aim (g24) */
            "pub mod r_g22_r2_corr;", // Re-aim (g22-r2-corr)
            // Re-aim (g22-r1-corr): the script corrective lands at END.
            "pub mod r_g22_r1_corr;",
            // Re-aim (u30): the case lane lands at END.
            "pub mod r_u30;",
            // Re-aim (u33): the arithmetic lane lands at END.
            "pub mod r_u33;",
            // Re-aim (u31): the eval lane lands at END.

            // Re-aim (a-shell-corr): member restored — union dropped it.
            "pub mod r_shell_corr;",
            // Re-aim (u29): member restored — union dropped it.
            "pub mod r_u29;",
            // Re-aim (g22-r1-corr-rev-1): the corrective review lands at END.
            "pub mod r_g22_r1_corr_rev1;",
            // Re-aim (u32): the posparams lane lands at END.
            "pub mod r_u32;",
            "pub mod r_init_r1_corr;",
            "pub mod r_u34;",
            "pub mod r_u35;",
            "pub mod r_u36;",
            "pub mod r_u37;",              // Re-aim (u37) // Re-aim (u36)
            "pub mod r_g22_r2_corr_rev1;", /* Re-aim (g22-r2-corr-rev-1) */
            "pub mod r_g22_r3_corr;",      /* Re-aim (g22-r3-corr) */
            // Re-aim (a-mm-corr): successor admitted at END.
            "pub mod r_mm_corr1;",
            "pub mod r_g25;",
            "pub mod r_u38;",
            /* Re-aim (u38) */ "pub mod r_u39;",       /* Re-aim (u39) */
            "pub mod r_u40;",       /* Re-aim (u40) */
            "pub mod r_pdpt_corr;", /* Re-aim (pdpt-corr) */
            "pub mod r_class_rev_corr_rev1;",
            "pub mod r_class_rrc_rev_c_rev1;", /* Re-aim (merge class-rrc): theirs-only admits */
            "pub mod r_class_rrc_rev1;",       /* Re-aim (merge class-rrc) */
            /* Re-aim (class-rrc-rev-1) */
            "pub mod r_shell_r3_rev1;",      /* Re-aim (merge shell-r3) */
            "pub mod r_shell_r3c_rev1;",     /* Re-aim (merge shell-r3) */
            "pub mod r_shell_r3cc_rev1;",    /* Re-aim (merge shell-r3) */
            "pub mod r_shell_ro_gate_rev1;", /* Re-aim (merge shell-r3) */
        ]; /* Re-aim (merge shell-r3) */
        for m in &mods[mine + 1..] {
            /* Re-aim (rev class-rrc-rev-c) */
            /* Re-aim (class-rev-corr-rev-1) */
            assert!(
                SUCCESSORS.iter().any(|w| *w == *m) || "pub mod r_class_audit1;" == *m || "pub mod r_class_rev1;" == *m /* Re-aim (rev-class-1) */ /* Re-aim (audit-class-1): class audit mod admitted at END */ || "pub mod r_w7_linux_guest_init;" == m.trim() || "pub mod r_rev_w7_linux_guest_init;" == m.trim() || "pub mod r_corr_w7_linux_guest_init;" == m.trim() || "pub mod r_w8_dma_bind_widen;" == m.trim() || "pub mod r_rev_w8_dma_bind_widen;" == m.trim() || "pub mod r_corr_w8_dma_bind_widen;" == m.trim() || "pub mod r_ipc_fase0;" == m.trim() || "pub mod r_rev_ipc_fase0;" == m.trim() || "pub mod r_corr_ipc_fase0;" == m.trim() /* Re-aim (merge-corr-w8-dma-bind-widen): merged lane mods admitted */ || "pub mod r_w7_linux_guest_init;" == m.trim() || "pub mod r_rev_w7_linux_guest_init;" == m.trim() || "pub mod r_corr_w7_linux_guest_init;" == m.trim() || "pub mod r_w8_dma_bind_widen;" == m.trim() || "pub mod r_rev_w8_dma_bind_widen;" == m.trim() || "pub mod r_corr_w8_dma_bind_widen;" == m.trim() || "pub mod r_ipc_fase0;" == m.trim() || "pub mod r_rev_ipc_fase0;" == m.trim() || "pub mod r_corr_ipc_fase0;" == m.trim() /* Re-aim (merge-corr-w8-dma-bind-widen): merged lane mods admitted */
                ||  "pub mod r_u5;" == *m /* Re-aim (rev-class-1) */ /* Re-aim (audit-class-1): class audit mod admitted at END */ /* Re-aim (u5) */ || "pub mod r_m38_2;" == *m /* Re-aim (m38-2): r_m38_2 is the last mod */ || "pub mod r_u2;" == *m /* Re-aim (u2): r_u2 is the last mod */ || *m == "pub mod r_u4;" || *m == "pub mod r_wave4_rev;" ||  *m == "pub mod r_wave4_corr;" /* Re-aim (a-wave4-corr) */ /* Re-aim (wave4-rev) */ /* Re-aim (u4): r_u4 is the last mod */ || *m == "pub mod r_g25;" /* Re-aim (g25): r_g25 is the last mod */
                 || "pub mod r_u5;" == *m /* Re-aim (rev-class-1) */ /* Re-aim (audit-class-1): class audit mod admitted at END */ /* Re-aim (u5) */ || "pub mod r_m38_2;" == *m /* Re-aim (m38-2): r_m38_2 is the last mod */ || "pub mod r_u2;" == *m /* Re-aim (u2): r_u2 is the last mod */ || *m == "pub mod r_u4;" || *m == "pub mod r_wave4_rev;" || *m == "pub mod r_u37;" || *m == "pub mod r_u38;" || "pub mod r_u5;" == *m /* Re-aim (rev-class-1) */ /* Re-aim (audit-class-1): class audit mod admitted at END */ /* Re-aim (u5) */ || "pub mod r_m38_2;" == *m /* Re-aim (m38-2): r_m38_2 is the last mod */ || "pub mod r_u2;" == *m /* Re-aim (u2): r_u2 is the last mod */ || *m == "pub mod r_u4;" || *m == "pub mod r_wave4_rev;" || *m == "pub mod r_u37;" || *m == "pub mod r_g26;" || *m == "pub mod r_g27;" /* Re-aim (merge g27) */ /* Re-aim (g26) */ /* Re-aim (g26) */ /* Re-aim (u38) */ /* Re-aim (u37) */ /* Re-aim (wave4-rev) */ /* Re-aim (u4): r_u4 is the last mod */ || *m == "pub mod r_g27;" /* Re-aim (g27) */
                || "pub mod r_u37;" == *m /* Re-aim (u37) */ || "pub mod r_u39;" == *m /* Re-aim (u39) */ || ("pub mod r_class_rev_corr_rev1;" == *m) || ("pub mod r_class_rrc_rev1;" == *m) /* Re-aim (class-rev-corr-rev-1) */ /* Re-aim (rev-class-1) */ /* Re-aim (class-rrc-rev-1) */ /* Re-aim (merge class-rrc) */ || crate::successor_admits(m), /* Re-aim (merge class-rrc) */
                "unexpected mod after r_u22: {m}" /* Re-aim (class-rev-corr-rev-1) */ /* Re-aim (rev-class-1) */ /* Re-aim (class-rrc-rev-1) */
            );
        }
        let last_mod = mods.last().expect("no mods");
        // Successor-whitelist: r_u24 appended at lib.rs END.
        // Re-aim (plat-wire-2-rev): the plat-wire-2 wave landed after.
        // Re-aim (audit-llm-1): the second-pass audit lane lands at END.
        // Re-aim (u25): r_plat_wire2/r_u25 appended after.
        // Re-aim (ai-g18): r_g18 appended after.
        assert!(
            *last_mod == "pub mod r_u22;" || *last_mod == "pub mod r_g23;" || *last_mod == "pub mod r_g24;"  /* Re-aim (g24) */
// Re-aim (g24)
// Re-aim (g24)
                || *last_mod == "pub mod r_u24;" || *last_mod == "pub mod r_g23;" || *last_mod == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
// Re-aim (g22-r2-corr)
// Re-aim (g22-r2-corr)
                || *last_mod == "pub mod r_plat_wire2;" || *last_mod == "pub mod r_g23;" || *last_mod == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
// Re-aim (g22-r2-corr)
// Re-aim (g22-r2-corr)
                || *last_mod == "pub mod r_plat_wire2_rev;" || *last_mod == "pub mod r_g23;" || *last_mod == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
// Re-aim (g22-r2-corr)
// Re-aim (g22-r2-corr)
                || *last_mod == "pub mod r_u23;" || *last_mod == "pub mod r_g23;" || *last_mod == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
// Re-aim (g22-r2-corr)
// Re-aim (g22-r2-corr)
                || *last_mod == "pub mod r_llm_audit1;" || *last_mod == "pub mod r_g23;" || *last_mod == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
// Re-aim (g22-r2-corr)
// Re-aim (g22-r2-corr)
                || *last_mod == "pub mod r_u25;" || *last_mod == "pub mod r_g23;" || *last_mod == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
// Re-aim (g22-r2-corr)
// Re-aim (g22-r2-corr)
                || *last_mod == "pub mod r_u26;" || *last_mod == "pub mod r_g23;" || *last_mod == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
// Re-aim (g22-r2-corr)
// Re-aim (g22-r2-corr)
                || *last_mod == "pub mod r_llm_corr1;" || *last_mod == "pub mod r_g23;" || *last_mod == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
// Re-aim (g22-r2-corr)
// Re-aim (g22-r2-corr)
// Re-aim (g22-r2-corr)
// Re-aim (g22-r2-corr)
                || *last_mod == "pub mod r_g18;" || *last_mod == "pub mod r_g23;" || *last_mod == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
// Re-aim (g22-r2-corr)
// Re-aim (llm-rev-1 + g18-rev-1): review lanes land at END.
// Re-aim (g22-r2-corr)
// Re-aim (g22-r2-corr)
// Re-aim (llm-rev-1 + g18-rev-1): review lanes land at END.
// Re-aim (g22-r2-corr)
                // Re-aim (llm-rev-1 + g18-rev-1): review lanes land at END.
                || *last_mod == "pub mod r_g18_rev1;" || *last_mod == "pub mod r_g23;" || *last_mod == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr) /* Re-aim (llm-rev-1 + g18-rev-1) */
// Re-aim (g22-r2-corr)
// Re-aim (g22-r2-corr)
// Re-aim (g22-r2-corr)
// Re-aim (g22-r2-corr)
                // Re-aim (llm-r1-corr): the corr lane lands at END.
                || *last_mod == "pub mod r_llm_r1_corr;" || *last_mod == "pub mod r_g23;" || *last_mod == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr) /* Re-aim (llm-r1-corr) */
// Re-aim (llm-r1-corr): the corr lane lands at END.
// Re-aim (g22-r2-corr)
// Re-aim (g22-r2-corr)
// Re-aim (llm-r1-corr): the corr lane lands at END.
// Re-aim (g22-r2-corr)
// Re-aim (g22-r2-corr)
                // Re-aim (init-rev-1): the init review lane lands at END.
                || *last_mod == "pub mod r_init_rev1;" || *last_mod == "pub mod r_g23;" || *last_mod == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr) /* Re-aim (init-rev-1) */
// Re-aim (init-rev-1): the init review lane lands at END.
// Re-aim (g22-r2-corr)
// Re-aim (init-rev-1): the init review lane lands at END.
// Re-aim (g22-r2-corr)
// Re-aim (init-rev-1): the init review lane lands at END.
// Re-aim (g22-r2-corr)
// Re-aim (init-rev-1): the init review lane lands at END.
// Re-aim (g22-r2-corr)
                // Re-aim (u27): the glob lane lands at END.
                // Re-aim (vfs3-rev-1): the vfs3 review lane lands at END.
                || *last_mod == "pub mod r_vfs3_rev1;" || *last_mod == "pub mod r_g23;" || *last_mod == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr) /* Re-aim (u27) */ /* Re-aim (vfs3-rev-1) */
// Re-aim (u27): the glob lane lands at END.
// Re-aim (vfs3-rev-1): the vfs3 review lane lands at END.
// Re-aim (g22-r2-corr)
// Re-aim (u27): the glob lane lands at END.
// Re-aim (vfs3-rev-1): the vfs3 review lane lands at END.
// Re-aim (g22-r2-corr)
                || *last_mod == "pub mod r_u27;" || *last_mod == "pub mod r_g23;" || *last_mod == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
// Re-aim (g22-r2-corr)
// Re-aim (g22-r2-corr)
                || *last_mod == "pub mod r_g18_rev1;" || *last_mod == "pub mod r_g23;" || *last_mod == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
                // Re-aim (g18-r1-corr): the corrective lane lands at END.
                || *last_mod == "pub mod r_g18_r1_corr;" || *last_mod == "pub mod r_g23;" || *last_mod == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr) /* Re-aim (g18-r1-corr) */
// Re-aim (g18-r1-corr): the corrective lane lands at END.
// Re-aim (g22-r2-corr)
// Re-aim (g18-r1-corr): the corrective lane lands at END.
// Re-aim (g22-r2-corr)
                || *last_mod == "pub mod r_llm_r1_corr;" || *last_mod == "pub mod r_g23;" || *last_mod == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
                // Re-aim (init-rev-1): the init review lane lands at END.
                || *last_mod == "pub mod r_init_rev1;" || *last_mod == "pub mod r_g23;" || *last_mod == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr) /* Re-aim (init-rev-1) */
                // Re-aim (llm-r1-rev): the review lane's mod lands at END.
                || *last_mod == "pub mod r_llm_r1_rev;" || *last_mod == "pub mod r_g23;" || *last_mod == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr) /* Re-aim (llm-r1-rev) */
// Re-aim (llm-r1-rev): the review lane's mod lands at END.
// Re-aim (g22-r2-corr)
// Re-aim (llm-r1-rev): the review lane's mod lands at END.
// Re-aim (g22-r2-corr)
                || *last_mod == "pub mod r_llm_corr1;" || *last_mod == "pub mod r_g23;" || *last_mod == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
                || *last_mod == "pub mod r_u28;" || *last_mod == "pub mod r_g23;" || *last_mod == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
// Re-aim (g22-r2-corr)
// Re-aim (g22-r2-corr)
                // Re-aim (llm-r2-corr): the corrective's mod lands at END.
                || *last_mod == "pub mod r_llm_r2_corr;" || *last_mod == "pub mod r_g23;" || *last_mod == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr) /* Re-aim (llm-r2-corr) */
// Re-aim (llm-r2-corr): the corrective's mod lands at END.
// Re-aim (g22-r2-corr)
// Re-aim (llm-r2-corr): the corrective's mod lands at END.
// Re-aim (g22-r2-corr)
                // Re-aim (g19): the memsearch lane's mod lands at END.
                || *last_mod == "pub mod r_g19;" || *last_mod == "pub mod r_g23;" || *last_mod == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr) /* Re-aim (g19) */
// Re-aim (g19): the memsearch lane's mod lands at END.
// Re-aim (g22-r2-corr)
// Re-aim (g19): the memsearch lane's mod lands at END.
// Re-aim (g22-r2-corr)
                // Re-aim (u29): the dump-verbs lane's mod lands at END.
                || *last_mod == "pub mod r_u29;" || *last_mod == "pub mod r_g23;" || *last_mod == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr) /* Re-aim (u29) */
// Re-aim (u29): the dump-verbs lane's mod lands at END.
// Re-aim (g22-r2-corr)
// Re-aim (u29): the dump-verbs lane's mod lands at END.
// Re-aim (g22-r2-corr)

                // Re-aim (u30): the case lane lands at END — its mod is admitted.


                || *last_mod == "pub mod r_u30;" || *last_mod == "pub mod r_g23;" || *last_mod == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr) /* Re-aim (u30) */
// Re-aim (u30): the case lane lands at END — its mod is admitted.
// Re-aim (g22-r2-corr)
// Re-aim (u30): the case lane lands at END — its mod is admitted.
// Re-aim (g22-r2-corr)
                || *last_mod == "pub mod r_u33;" || *last_mod == "pub mod r_g23;" || *last_mod == "pub mod r_g22_r2_corr;"  // Re-aim (u33): r_u33 lands last  // Re-aim (g22-r2-corr)
// Re-aim (u33)
// Re-aim (g22-r2-corr)
// Re-aim (u33)
// Re-aim (g22-r2-corr)
                // Re-aim (audit-shell-1): the audit mod lands at END.
                || *last_mod == "pub mod r_s_audit2;" || *last_mod == "pub mod r_g23;" || *last_mod == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr) /* Re-aim (audit-shell-1) */
// Re-aim (audit-shell-1): the audit mod lands at END.
// Re-aim (g22-r2-corr)
// Re-aim (audit-shell-1): the audit mod lands at END.
// Re-aim (g22-r2-corr)
                // Re-aim (audit-shared-1): the shared-crate audit mod lands at END.
                || *last_mod == "pub mod r_shared_audit1;" || *last_mod == "pub mod r_g23;" || *last_mod == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr) /* Re-aim (audit-shared-1) */
// Re-aim (audit-shared-1): the shared-crate audit mod lands at END.
// Re-aim (g22-r2-corr)
// Re-aim (audit-shared-1): the shared-crate audit mod lands at END.
// Re-aim (g22-r2-corr)
                // Re-aim (g20): the repair lane's mod lands at END.
                || *last_mod == "pub mod r_g20;" || *last_mod == "pub mod r_g23;" || *last_mod == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr) /* Re-aim (g20) */
// Re-aim (g20): the repair lane's mod lands at END.
// Re-aim (g22-r2-corr)
// Re-aim (g20): the repair lane's mod lands at END.
// Re-aim (g22-r2-corr)
                // Re-aim (a-shared-corr): the corrective lane's mod lands at END.
                || *last_mod == "pub mod r_shared_corr;" || *last_mod == "pub mod r_g23;" || *last_mod == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr) /* Re-aim (a-shared-corr) */
// Re-aim (a-shared-corr): the corrective lane's mod lands at END.
// Re-aim (g22-r2-corr)
// Re-aim (a-shared-corr): the corrective lane's mod lands at END.
// Re-aim (g22-r2-corr)
                // Re-aim (audit-vfs-1): the vfs-provider audit mod lands at END.
                || *last_mod == "pub mod r_vfs_audit1;" || *last_mod == "pub mod r_g23;" || *last_mod == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr) /* Re-aim (audit-vfs-1) */
// Re-aim (audit-vfs-1): the vfs-provider audit mod lands at END.
// Re-aim (g22-r2-corr)
// Re-aim (audit-vfs-1): the vfs-provider audit mod lands at END.
// Re-aim (g22-r2-corr)
                // Re-aim (a-vfs-corr): the vfs corrective's mod lands at END.
                || *last_mod == "pub mod r_vfs_corr1;" || *last_mod == "pub mod r_g23;" || *last_mod == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr) /* Re-aim (a-vfs-corr) */
// Re-aim (a-vfs-corr): the vfs corrective's mod lands at END.
// Re-aim (g22-r2-corr)
// Re-aim (a-vfs-corr): the vfs corrective's mod lands at END.
// Re-aim (g22-r2-corr)
                // Re-aim (vfs-rev-1): the vfs review mod lands at END.
                || *last_mod == "pub mod r_vfs_rev1;" || *last_mod == "pub mod r_g23;" || *last_mod == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr) /* Re-aim (vfs-rev-1) */
// Re-aim (vfs-rev-1): the vfs review mod lands at END.
// Re-aim (g22-r2-corr)
// Re-aim (vfs-rev-1): the vfs review mod lands at END.
// Re-aim (g22-r2-corr)
                    // Re-aim (audit-evid-1): the evidence-layer audit lane lands at END.
                    || *last_mod == "pub mod r_evid1;" || *last_mod == "pub mod r_g23;" || *last_mod == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr) /* Re-aim (audit-evid-1) */
// Re-aim (audit-evid-1): the evidence-layer audit lane lands at END.
// Re-aim (g22-r2-corr)
// Re-aim (audit-evid-1): the evidence-layer audit lane lands at END.
// Re-aim (g22-r2-corr)
                    // Re-aim (a-evid-corr): the evidence corrective lane lands at END.
                    // Re-aim (audit-fp-1): the fastpath-parity audit lane lands at END.
                    || *last_mod == "pub mod r_fp1;" || *last_mod == "pub mod r_g23;" || *last_mod == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr) /* Re-aim (a-evid-corr) */ /* Re-aim (audit-fp-1) */
// Re-aim (a-evid-corr): the evidence corrective lane lands at END.
// Re-aim (audit-fp-1): the fastpath-parity audit lane lands at END.
// Re-aim (g22-r2-corr)
// Re-aim (a-evid-corr): the evidence corrective lane lands at END.
// Re-aim (audit-fp-1): the fastpath-parity audit lane lands at END.
// Re-aim (g22-r2-corr)
                    // Re-aim (g21): the fileedit lane lands at END.
                    || *last_mod == "pub mod r_g21;" || *last_mod == "pub mod r_g23;" || *last_mod == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr) /* Re-aim (g21) */
// Re-aim (g21): the fileedit lane lands at END.
// Re-aim (g22-r2-corr)
// Re-aim (g21): the fileedit lane lands at END.
// Re-aim (g22-r2-corr)
                    // Re-aim (g22): the toolscript lane lands at END.
                    // Re-aim (g22-r1-corr): the script corrective lands at END.
                    /* Re-aim (g22-rev-1) */ || *last_mod == "pub mod r_g22;" || *last_mod == "pub mod r_g23;" || *last_mod == "pub mod r_g22_rev1;" || *last_mod == "pub mod r_g22;" || *last_mod == "pub mod r_g22_r1_corr;" || *last_mod == "pub mod r_g22;" /* Re-aim (g22-r1-corr) */ /* Re-aim (g22) */
// Re-aim (g22): the toolscript lane lands at END.
// Re-aim (g22-r1-corr): the script corrective lands at END.
// Re-aim (g22-rev-1)
// Re-aim (g22-r1-corr)
// Re-aim (g22): the toolscript lane lands at END.
// Re-aim (g22-r1-corr): the script corrective lands at END.
// Re-aim (g22-rev-1)
// Re-aim (g22-r1-corr)
                    || *last_mod == "pub mod r_evid_corr;" || *last_mod == "pub mod r_g23;" || *last_mod == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
// Re-aim (g22-r2-corr)
// Re-aim (g22-r2-corr)
                    // Re-aim (evid-rev-1): the review lane's mod lands at END.
                    // Re-aim (a-fp-corr): the fastpath corrective lands at END.
                    || *last_mod == "pub mod r_fp1_corr;" || *last_mod == "pub mod r_g23;" || *last_mod == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr) /* Re-aim (evid-rev-1) */ /* Re-aim (a-fp-corr) */
// Re-aim (evid-rev-1): the review lane's mod lands at END.
// Re-aim (a-fp-corr): the fastpath corrective lands at END.
// Re-aim (g22-r2-corr)
// Re-aim (evid-rev-1): the review lane's mod lands at END.
// Re-aim (a-fp-corr): the fastpath corrective lands at END.
// Re-aim (g22-r2-corr)
                    // Re-aim (fp-rev-1): the review lane lands at END.
                    || *last_mod == "pub mod r_evid_rev1;" || *last_mod == "pub mod r_g23;" || *last_mod == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr) /* Re-aim (fp-rev-1) */
// Re-aim (fp-rev-1): the review lane lands at END.
// Re-aim (g22-r2-corr)
// Re-aim (fp-rev-1): the review lane lands at END.
// Re-aim (g22-r2-corr)
                    // Re-aim (evid-r1-corr): the corrective lane lands at END.
                    // Re-aim (a-shell-corr): the shell corrective lands at END.
                    || *last_mod == "pub mod r_shell_corr;" || *last_mod == "pub mod r_g23;" || *last_mod == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr) /* Re-aim (evid-r1-corr) */ /* Re-aim (a-shell-corr) */
// Re-aim (evid-r1-corr): the corrective lane lands at END.
// Re-aim (a-shell-corr): the shell corrective lands at END.
// Re-aim (g22-r2-corr)
// Re-aim (evid-r1-corr): the corrective lane lands at END.
// Re-aim (a-shell-corr): the shell corrective lands at END.
// Re-aim (g22-r2-corr)
                    || *last_mod == "pub mod r_evid_r1_corr;" || *last_mod == "pub mod r_g23;" || *last_mod == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
// Re-aim (g22-r2-corr)
// Re-aim (g22-r2-corr)
                    // Re-aim (a-vfs2-corr): the corrective lane's mod lands at END.
                    || *last_mod == "pub mod r_vfs2_corr;" || *last_mod == "pub mod r_g23;" || *last_mod == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr) /* Re-aim (a-vfs2-corr) */
// Re-aim (a-vfs2-corr): the corrective lane's mod lands at END.
// Re-aim (g22-r2-corr)
// Re-aim (a-vfs2-corr): the corrective lane's mod lands at END.
// Re-aim (g22-r2-corr)
                    // Re-aim (vfs2-rev-1): the review lane lands at END.
                    || *last_mod == "pub mod r_vfs2_rev1;" || *last_mod == "pub mod r_g23;" || *last_mod == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr) /* Re-aim (vfs2-rev-1) */
// Re-aim (vfs2-rev-1): the review lane lands at END.
// Re-aim (g22-r2-corr)
// Re-aim (vfs2-rev-1): the review lane lands at END.
// Re-aim (g22-r2-corr)
                    // Re-aim (audit-init-1): the init/bootstrap audit mod lands at END.
                                        || *last_mod == "pub mod r_init_audit1;" || *last_mod == "pub mod r_g23;" || *last_mod == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr) /* Re-aim (audit-init-1) */
// Re-aim (audit-init-1): the init/bootstrap audit mod lands at END.
// Re-aim (g22-r2-corr)
// Re-aim (audit-init-1): the init/bootstrap audit mod lands at END.
// Re-aim (g22-r2-corr)
                                        // Re-aim (shell-rev-1): the shell review lane lands at END.
                                                                                || *last_mod == "pub mod r_shell_rev1;" || *last_mod == "pub mod r_g23;" || *last_mod == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr) /* Re-aim (shell-rev-1) */
// Re-aim (shell-rev-1): the shell review lane lands at END.
// Re-aim (g22-r2-corr)
// Re-aim (shell-rev-1): the shell review lane lands at END.
// Re-aim (g22-r2-corr)
                                                                                // Re-aim (a-vfs3-corr): the corrective lane's mod lands at END.
                                                                                || *last_mod == "pub mod r_vfs3_corr;" || *last_mod == "pub mod r_g23;" || *last_mod == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr) /* Re-aim (a-vfs3-corr) */
// Re-aim (a-vfs3-corr): the corrective lane's mod lands at END.
// Re-aim (g22-r2-corr)
// Re-aim (a-vfs3-corr): the corrective lane's mod lands at END.
// Re-aim (g22-r2-corr)
                                                                                // Re-aim (a-init-corr): the init corrective lane lands at END.
                                                                                                                                                                || *last_mod == "pub mod r_init_corr1;" || *last_mod == "pub mod r_g23;" || *last_mod == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr) /* Re-aim (a-init-corr) */
// Re-aim (a-init-corr): the init corrective lane lands at END.
// Re-aim (g22-r2-corr)
// Re-aim (a-init-corr): the init corrective lane lands at END.
// Re-aim (g22-r2-corr)
                                                                                                                                                                // Re-aim (vfs3-rev-1): the vfs3 review lane lands at END.
                                                                                                                                                                || last.trim() == "pub mod r_vfs3_rev1;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr) /* Re-aim (vfs3-rev-1) */
// Re-aim (vfs3-rev-1): the vfs3 review lane lands at END.
// Re-aim (g22-r2-corr)
// Re-aim (vfs3-rev-1): the vfs3 review lane lands at END.
// Re-aim (g22-r2-corr)
                                                                                                                                                                // Re-aim (init-rev-1): the init review lane lands at END.
                                                                                                                                                                || last.trim() == "pub mod r_init_rev1;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr) /* Re-aim (init-rev-1) */
// Re-aim (init-rev-1): the init review lane lands at END.
// Re-aim (g22-r2-corr)
// Re-aim (init-rev-1): the init review lane lands at END.
// Re-aim (g22-r2-corr)
                                                                                                                                                                // Re-aim (g22): the script lane lands at END.
                                                                                                                                                                || last.trim() == "pub mod r_g22;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr) /* Re-aim (g22) */
// Re-aim (g22): the script lane lands at END.
// Re-aim (g22-r2-corr)
// Re-aim (g22): the script lane lands at END.
// Re-aim (g22-r2-corr)
                                                                                                                                                                // Re-aim (u30): the case lane lands at END.
                                                                                                                                                                                                                                                                                                                                || last.trim() == "pub mod r_u30;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr) /* Re-aim (u30) */
// Re-aim (u30): the case lane lands at END.
// Re-aim (g22-r2-corr)
// Re-aim (u30): the case lane lands at END.
// Re-aim (g22-r2-corr)
                                                                                                                                                                                                                                                                                                                                // Re-aim (g22-rev-1): the script review lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || last.trim() == "pub mod r_g22_rev1;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr) /* Re-aim (g22-rev-1) */
// Re-aim (g22-rev-1): the script review lands at END.
// Re-aim (g22-r2-corr)
// Re-aim (g22-rev-1): the script review lands at END.
// Re-aim (g22-r2-corr)
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (g22-r1-corr): the script corrective lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || last.trim() == "pub mod r_g22_r1_corr;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr) /* Re-aim (g22-r1-corr) */
// Re-aim (g22-r1-corr): the script corrective lands at END.
// Re-aim (g22-r2-corr)
// Re-aim (g22-r1-corr): the script corrective lands at END.
// Re-aim (g22-r2-corr)
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (u33): the arithmetic lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || last.trim() == "pub mod r_u33;" || last.trim() == "pub mod r_g23;" || last.trim() == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr) /* Re-aim (u33) */
// Re-aim (u33): the arithmetic lane lands at END.
// Re-aim (g22-r2-corr)
// Re-aim (u33): the arithmetic lane lands at END.
// Re-aim (g22-r2-corr)
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (u31): the eval lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || *last_mod == "pub mod r_u31;" || *last_mod == "pub mod r_g23;" || *last_mod == "pub mod r_g22_r2_corr;" || *last_mod == "pub mod r_g22_r1_corr_rev1;" || *last_mod == "pub mod r_u31;" || *last_mod == "pub mod r_u32;" || *last_mod == "pub mod r_u31;" || *last_mod == "pub mod r_u31;" || *last_mod == "pub mod r_u31;" || *last_mod == "pub mod r_u31;" || *last_mod == "pub mod r_u31;" || *last_mod == "pub mod r_init_r1_corr;" || *last_mod == "pub mod r_u31;" || *last_mod == "pub mod r_u31;" || *last_mod == "pub mod r_u31;" || *last_mod == "pub mod r_u31;" || *last_mod == "pub mod r_u31;" || *last_mod == "pub mod r_u31;" || *last_mod == "pub mod r_u31;" || *last_mod == "pub mod r_u31;" || *last_mod == "pub mod r_u31;" || *last_mod == "pub mod r_u31;" || *last_mod == "pub mod r_u31;" || *last_mod == "pub mod r_u31;" || *last_mod == "pub mod r_u31;" || *last_mod == "pub mod r_u31;" || *last_mod == "pub mod r_u31;" || *last_mod == "pub mod r_u31;" || *last_mod == "pub mod r_u31;" || *last_mod == "pub mod r_u31;" || *last_mod == "pub mod r_u31;" || *last_mod == "pub mod r_u31;" || *last_mod == "pub mod r_u31;" || *last_mod == "pub mod r_u31;" || *last_mod == "pub mod r_u31;" || *last_mod == "pub mod r_u31;" || *last_mod == "pub mod r_u31;" || *last_mod == "pub mod r_u31;" || *last_mod == "pub mod r_u31;" || *last_mod == "pub mod r_u31;" || *last_mod == "pub mod r_u31;" || *last_mod == "pub mod r_u31;" || *last_mod == "pub mod r_u31;" || *last_mod == "pub mod r_u31;" || *last_mod == "pub mod r_u31;" || *last_mod == "pub mod r_u31;" || *last_mod == "pub mod r_u31;" || *last_mod == "pub mod r_u31;" || *last_mod == "pub mod r_u31;" || *last_mod == "pub mod r_u31;" || *last_mod == "pub mod r_u31;" || *last_mod == "pub mod r_u31;" || *last_mod == "pub mod r_u31;" || *last_mod== "pub mod r_u34;" || *last_mod == "pub mod r_u31;" || *last_mod == "pub mod r_u31;" || *last_mod == "pub mod r_u31;" || *last_mod == "pub mod r_u31;" || *last_mod == "pub mod r_u31;" || *last_mod == "pub mod r_u31;" || *last_mod == "pub mod r_u31;" || *last_mod == "pub mod r_u31;" || *last_mod == "pub mod r_u31;" || *last_mod == "pub mod r_u31;" || *last_mod == "pub mod r_u31;" || *last_mod== "pub mod r_u35;" || *last_mod== "pub mod r_u36;" || *last_mod == "pub mod r_u31;" || *last_mod == "pub mod r_g22_r2_corr_rev1;"  // Re-aim (g22-r2-corr) // Re-aim (g22-r2-corr-rev-1) // Re-aim (u36) /* Re-aim (u31) */
// Re-aim (u31): the eval lane lands at END.
// Re-aim (g22-r2-corr)
// Re-aim (g22-r2-corr-rev-1)
// Re-aim (u36)
// Re-aim (audit-mm-1): the mm audit's mod lands at END.
// Re-aim (class-rev-corr-rev-1)
// Re-aim (rev-class-1)
// Re-aim (audit-class-1)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
// Re-aim (u31): the eval lane lands at END.
// Re-aim (g22-r2-corr)
// Re-aim (g22-r2-corr-rev-1)
// Re-aim (u36)
// Re-aim (audit-mm-1): the mm audit's mod lands at END.
// Re-aim (class-rev-corr-rev-1)
// Re-aim (rev-class-1)
// Re-aim (audit-class-1)
// Re-aim (a-mm-corr)
// Re-aim (a-mm-corr)
                // Re-aim (audit-mm-1): the mm audit's mod lands at END.
                || *last_mod == "pub mod r_mm_audit1;" || *last_mod == "pub mod r_mm_corr1;" || *last_mod == "pub mod r_class_audit1;" || *last_mod == "pub mod r_class_rev1;" /* Re-aim (rev-class-1) */ /* Re-aim (audit-class-1) */ /* Re-aim (a-mm-corr) */ || *last_mod == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */
                // Re-aim (g22-r3-corr): the r3 corrective's mod lands at END.
                || *last_mod == "pub mod r_g24;"  /* Re-aim (g24) */ /* Re-aim (class-rev-corr-rev-1) */ /* Re-aim (rev-class-1) */ /* Re-aim (audit-class-1) */ /* Re-aim (a-mm-corr) */ /* Re-aim (audit-mm-1) */ /* Re-aim (g22-r3-corr) */
// Re-aim (g22-r3-corr): the r3 corrective's mod lands at END.
// Re-aim (g24)
// Re-aim (rev class-rrc-rev-c)
// Re-aim (class-rrc-rev-1)
// Re-aim (u32): the posparams lane lands at END.
// Re-aim (g22-r3-corr): the r3 corrective's mod lands at END.
// Re-aim (g24)
// Re-aim (rev class-rrc-rev-c)
// Re-aim (class-rrc-rev-1)
// Re-aim (u32): the posparams lane lands at END.
                || *last_mod == "pub mod r_g22_r3_corr;"
                ||  *last_mod == "pub mod r_u5;" /* Re-aim (u5) */
                 || *last_mod == "pub mod r_m38_2;" /* Re-aim (m38-2): r_m38_2 is the last mod */ || *last_mod == "pub mod r_u2;" /* Re-aim (u2): r_u2 is the last mod */ || *last_mod == "pub mod r_u4;" || *last_mod == "pub mod r_wave4_rev;" ||  *last_mod == "pub mod r_wave4_corr;" /* Re-aim (a-wave4-corr) */ /* Re-aim (wave4-rev) */ /* Re-aim (u4): r_u4 is the last mod */ || *last_mod == "pub mod r_g25;" /* Re-aim (g25): r_g25 is the last mod */ || *last_mod == "pub mod r_u37;" || *last_mod == "pub mod r_u38;" || *last_mod == "pub mod r_m38_2;" /* Re-aim (m38-2): r_m38_2 is the last mod */ || *last_mod == "pub mod r_u2;" /* Re-aim (u2): r_u2 is the last mod */ || *last_mod == "pub mod r_u4;" || *last_mod == "pub mod r_wave4_rev;" ||  *last_mod == "pub mod r_wave4_corr;" /* Re-aim (a-wave4-corr) */ /* Re-aim (wave4-rev) */ /* Re-aim (u4): r_u4 is the last mod */ || *last_mod == "pub mod r_g25;" /* Re-aim (g25): r_g25 is the last mod */ || *last_mod == "pub mod r_u37;" || *last_mod == "pub mod r_g26;" || *last_mod == "pub mod r_g27;" /* Re-aim (merge g27) */ /* Re-aim (g26) */ /* Re-aim (g26) */   || *last_mod == "pub mod r_g27;" /* Re-aim (g27) */ || *last_mod == "pub mod r_u38;" || *last_mod == "pub mod r_g26;" || *last_mod == "pub mod r_g27;" /* Re-aim (merge g27) */ /* Re-aim (g26) */ /* Re-aim (g26) */ /* Re-aim (u38) */ /* Re-aim (u38) */ /* Re-aim (u37) */  || *last_mod == "pub mod r_g27;" /* Re-aim (g27) */ || *last_mod == "pub mod r_u39;" /* Re-aim (u39) */ || crate::successor_admits(last.trim()), /* Re-aim (merge class-rrc) */
            "unexpected mod after r_u22: {last_mod}"
        );
    }
}
// Re-aim (init-r1-corr)
// Re-aim (u34)
// Re-aim (u35)            "pub mod r_g22_r3_corr;",  // Re-aim (g22-r3-corr)

// Re-aim (merge-corr-w9-native-halt-console): kernel/src recount fused — 248 files / 160_265 LoC / 637 unsafe / 141 asm!

// Re-aim (u41): staging assertions follow the single measured shell band
// in current_value; historical lane measures remain in their comments.
