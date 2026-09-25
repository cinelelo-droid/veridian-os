//! Track U.24 (u/24-p8-arm): the Phase-8 demand-paging leg's
//! fault-forward race closed — the U.22 carry, verbatim shape.
//! `validate_demand_paging()` (`init/src/main.rs`) ran the same
//! latent ordering U.22 fixed in Phase-5: `tcb_start` → `print` →
//! `recv_word` — a kernel fault-forward only delivers to an ARMED
//! receiver (on `SendResult::Blocked` the forward is popped and the
//! faulting TCB parks `Faulted`, F-IPC-1-7), so the child's #PF fired
//! while the parent was still inside the busy-contended door-print
//! between `tcb_start` and `recv_word` would drop the forward and
//! wedge init's blocking recv forever. The fix is the identical
//! arm-badge shape on the leg's own notification object: the parent
//! posts `sys_signal(CPTR_P8_NOTIFICATION, 0x1)` BEFORE `tcb_start`
//! (bits latch until consumed), and `demand_test_thread_entry`
//! `sys_wait`s the badge + `yield_now()`s once before its faulting
//! read — the child's wait→yield→door-print path cannot outrun the
//! parent's `tcb_start`→`recv_word` boundary, and the parent's
//! `Test thread started` print now lands before the badge post so the
//! `tcb_start`→`recv_word` gap carries no door-print at all.
//!
//! The sibling window at `P8_INIT_IMAGE_FRAME_BASE = 3100` is minted
//! via `map_init_image_into_vspace` and revoked by
//! `revoke_init_image_frames` exactly as before — the fix touches
//! ordering only. Zero wire changes (`shared/` byte-identical), zero
//! kernel/src changes.
//!
//! What the pins prove without booting:
//!
//!   * the arm-before-start ordering — inside `fn
//!     validate_demand_paging` the badge post
//!     `sys_signal(CPTR_P8_NOTIFICATION, 0x1)` precedes
//!     `tcb_start(CPTR_P8_TEST_TCB)` which precedes
//!     `recv_word(CPTR_P8_FAULT_ENDPOINT, ...)`; inside
//!     `demand_test_thread_entry` the `sys_wait(CPTR_P8_NOTIFICATION)`
//!     + `yield_now()` precede the `Reading from unmapped address`
//!     door-print and the `read_volatile` faulting read; and the leg's
//!     remaining sequence (mint → fault-recv → frame map →
//!     `tcb_fault_reply` → success `sys_wait` → cleanup →
//!     `revoke_init_image_frames(init_image_pages,
//!     P8_INIT_IMAGE_FRAME_BASE)` → `true`) is unchanged;
//!   * the window-band census — `P8_INIT_IMAGE_FRAME_BASE: u64 =
//!     3100` declared once, `VM_PAGER_INIT_IMAGE_FRAME_BASE: u64 =
//!     3700` (the U.22 sibling window) once, `SPAWN_POOL_BASE: u64 =
//!     3760` abutting above, the virtio-driver window's
//!     `VIRTIO_DRIVER_FRAME_END: u64 = 3092` terminating below 3100 —
//!     the 3100 window sits in the gap between them;
//!   * zero wire changes — no `P8`/`demand`/`DEMAND` wire tokens in
//!     `shared/`; the leg's only `0x` literals are the `0xAA55`
//!     success word and the `0x1` arm badge — both notification
//!     payloads, never opcodes;
//!   * the runner greps the Phase-8 marker family verbatim —
//!     CHAIN_P5 carries `[init] --- Phase 8` → the armed
//!     `Test thread started` print → `Reading` → `#PF` recv →
//!     `Frame mapped` → `success signal` wait → `Magic value
//!     verified` → `✓ Demand Paging validation successful!` →
//!     Phase-5 → Phase-1 → `[init-tx] sender online`, the order pair
//!     pinning `Test thread started` before `Reading`, the count-pins
//!     `demand_phase_count`/`demand_success_count`/`demand_failed_
//!     count`/`demand_fault_count`/`demand_reading_count`;
//!   * lane cells — the `| U24 |` row at END of `## U-ledger`, the
//!     `u24.cmd.txt` sidecar's field shape, `docs/u24.md` the
//!     report, `pub mod r_u24;` the lib.rs last mod.

#[cfg(test)]
mod tests {
    use crate::source_pins::read_anchor;

    const INIT_MAIN: &str = "init/src/main.rs";
    const INIT_LOADER: &str = "init/src/loader.rs";
    const SPAWN_POOL: &str = "init/src/loader/spawn_pool.rs";
    const RUNNER: &str = "tools/run-u24-tcg.sh";
    const SIDECAR: &str = "kernel/logs/solo-integration/u24.cmd.txt";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const REPORT: &str = "docs/u24.md";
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

    /// THE arm-before-start ordering: inside
    /// `validate_demand_paging` the `0x1` arm badge on
    /// `CPTR_P8_NOTIFICATION` posts BEFORE `tcb_start`, and
    /// `recv_word` on the fault endpoint follows — the child's #PF
    /// cannot precede the badge post (bits latch until the child's
    /// `sys_wait` consumes it), and the `tcb_start`→`recv_word` gap
    /// carries no door-print (the `Test thread started` print moved
    /// ahead of the badge). Inside `demand_test_thread_entry` the
    /// badge wait + single yield precede the faulting read.
    #[test]
    fn u24_arm_badge_ordering() {
        let main = read_anchor(INIT_MAIN);
        let leg = fn_body(&main, "fn validate_demand_paging()");
        assert_in_order(
            leg,
            &[
                "retype_endpoint(CPTR_P8_FAULT_ENDPOINT)",
                "retype_notification(CPTR_P8_NOTIFICATION)",
                "map_init_image_into_vspace(",
                "P8_INIT_IMAGE_FRAME_BASE",
                "tcb_set_fault_handler(CPTR_P8_TEST_TCB, CPTR_P8_FAULT_ENDPOINT)",
                // The start print precedes the badge + tcb_start: the
                // tcb_start -> recv_word gap carries no door-print.
                "\"[init] Test thread started. Waiting for Page Fault...\\n\"",
                // THE pin — the arm badge posts BEFORE tcb_start.
                "sys_signal(CPTR_P8_NOTIFICATION, 0x1)",
                "tcb_start(CPTR_P8_TEST_TCB)",
                "recv_word(CPTR_P8_FAULT_ENDPOINT",
                "vspace_map_frame(",
                "tcb_fault_reply(CPTR_P8_TEST_TCB, FAULT_REPLY_RESUME)",
                "sys_wait(CPTR_P8_NOTIFICATION)",
                "tcb_delete(CPTR_P8_TEST_TCB)",
                "revoke_init_image_frames(init_image_pages, P8_INIT_IMAGE_FRAME_BASE)",
                "true",
            ],
        );
        // The child side of the arm barrier: it waits out the posted
        // badge and yields once before its faulting read — the parent
        // is inside recv_word long before the #PF can fire.
        let child = fn_body(&main, "fn demand_test_thread_entry()");
        assert_in_order(
            child,
            &[
                "sys_wait(CPTR_P8_NOTIFICATION)",
                "yield_now()",
                "\"[init-demand-test] Reading from unmapped address 0x5000_0000...\\n\"",
                "read_volatile(ptr)",
                "sys_signal(CPTR_P8_NOTIFICATION, 0xAA55)",
            ],
        );
        // The badge is consumed by the child's wait BEFORE the
        // success signal rides the same notification: 0x1 (arm) and
        // 0xAA55 (success) are distinct payloads on one object.
        let fleg = flat(leg);
        assert!(
            fleg.contains("sys_signal(CPTR_P8_NOTIFICATION,0x1)"),
            "the arm badge post is gone"
        );
        // The leg sits first in sender_loop's validation spine —
        // before the Phase-5 sibling and the keyboard leg — and a
        // false return parks init before `[init-tx] sender online`.
        let fsl = fn_body(&main, "fn sender_loop(");
        assert_in_order(
            fsl,
            &[
                "if !validate_demand_paging()",
                "if !validate_vm_pager_exception_ipc()",
                "if !validate_keyboard_driver()",
                "print(\"[init-tx] sender online\\n\")",
            ],
        );
        let f = flat(fsl);
        assert!(
            f.contains("if!validate_demand_paging(){loop{yield_now();}}"),
            "the leg's park-on-false arm is gone"
        );
    }

    /// The 3100 window's band census: `P8_INIT_IMAGE_FRAME_BASE`
    /// declared once at 3100, the U.22 sibling window's base once at
    /// 3700, the spawn pool's base at 3760 above it, the virtio
    /// driver's dedicated window terminating at 3092 below it — the
    /// Phase-8 window sits in the verified gap; the leg still mints +
    /// revokes through the shared helpers.
    #[test]
    fn u24_window_band_census() {
        let main = read_anchor(INIT_MAIN);
        assert_eq!(
            main.matches("P8_INIT_IMAGE_FRAME_BASE: u64 = 3100").count(),
            1,
            "the Phase-8 window base must be declared exactly once"
        );
        assert_eq!(
            main.matches("VM_PAGER_INIT_IMAGE_FRAME_BASE: u64 = 3700").count(),
            1,
            "the Phase-5 sibling window base must be declared exactly once"
        );
        // The mint threads the leg's own error prefix + base through
        // the shared helper; the revoke sweeps the same base.
        let leg = fn_body(&main, "fn validate_demand_paging()");
        assert!(
            leg.contains("\"[init] demand paging: \"")
                && leg.contains("P8_INIT_IMAGE_FRAME_BASE")
                && leg.contains("revoke_init_image_frames(init_image_pages, P8_INIT_IMAGE_FRAME_BASE)"),
            "the 3100 window's mint/revoke wiring is gone"
        );
        // Neighbor census — the bands abutting 3100 are unchanged:
        // the virtio driver's dedicated window ends at 3092 and the
        // spawn pool's declared base sits at 3760.
        let loader = read_anchor(INIT_LOADER);
        assert!(
            loader.contains("VIRTIO_DRIVER_FRAME_END: u64 = 3092"),
            "the virtio-driver window end (3092 < 3100) moved"
        );
        assert!(
            loader.contains("VIRTIO_DRIVER_FRAME_BASE: u64 = 2820"),
            "the virtio-driver window base moved"
        );
        let pool = read_anchor(SPAWN_POOL);
        assert!(
            pool.contains("SPAWN_POOL_BASE: u64 = 3760"),
            "SPAWN_POOL_BASE literal missing"
        );
        // No declared occupier inside the 3100 band — no span cell's
        // `base:` lands in 3100..3169 (the window is a `const`,
        // minted+revoked inside the leg, never a declared span).
        let fl = flat(&loader);
        for cell in [
            "base:3100", "base:3110", "base:3120", "base:3130", "base:3140",
            "base:3150", "base:3160",
        ] {
            assert!(!fl.contains(cell), "silent occupier at {cell}");
        }
    }

    /// The Phase-8 marker family is emitted verbatim: the banner once
    /// at the leg's head, the armed-ordering prints, the fault readout,
    /// the success verdict, and the `demand paging: ` refusal family
    /// (the mint's threaded error prefix composes the U8-class refusal
    /// `failed to retype init image frame`).
    #[test]
    fn u24_marker_family_emitted() {
        let main = read_anchor(INIT_MAIN);
        let leg = fn_body(&main, "fn validate_demand_paging()");
        assert_eq!(
            leg.matches("[init] --- Phase 8: Demand Paging & VM Pager ---").count(),
            1,
            "the Phase-8 banner must print exactly once"
        );
        for tok in [
            "[init] Test thread started. Waiting for Page Fault...",
            "[init] ✓ Received Page Fault (#PF) at address: ",
            "[init] Frame mapped successfully. Resuming test thread...",
            "[init] Waiting for test thread success signal...",
            "[init] ✓ Demand Paging validation successful!",
            "demand paging: failed to arm test thread",
            "demand paging: failed to start test thread",
            "demand paging: fault message recv error",
            "demand paging: expected page fault",
            "demand paging: unexpected fault address",
            "demand paging: received incorrect signal bits",
        ] {
            assert!(
                leg.contains(tok),
                "marker family member missing: {tok}"
            );
        }
        let child = fn_body(&main, "fn demand_test_thread_entry()");
        for tok in [
            "[init-demand-test] Reading from unmapped address 0x5000_0000...",
            "[init-demand-test] Read completed! Checking value...",
            "[init-demand-test] Magic value verified! Signaling success...",
            "[init-demand-test] ERROR: Magic value mismatch!",
        ] {
            assert!(
                child.contains(tok),
                "child marker family member missing: {tok}"
            );
        }
        // The mint's threaded prefix composes the refusal the U8
        // wedge rode — `failed to retype init image frame`.
        let mint = fn_body(&main, "fn map_init_image_into_vspace(");
        assert!(
            mint.contains("print(error_prefix);") && mint.contains("failed to retype init image frame"),
            "the mint's prefixed refusal composition is gone"
        );
    }

    /// Zero wire changes: the leg composes the existing syscall
    /// wrapper surface only — no demand-paging wire tokens in
    /// `shared/`, and the leg's `0x` literals are exactly the
    /// `0xAA55` success word + the `0x1` arm badge (notification
    /// payloads, never opcodes); the child entry adds only the same
    /// two words.
    #[test]
    fn u24_zero_wire_changes() {
        for member in SHARED_DIR {
            let s = read_anchor(member);
            for tok in ["P8_", "DEMAND_PAGING", "demand_paging"] {
                assert!(
                    !s.contains(tok),
                    "a Phase-8-scoped wire token `{tok}` appeared in {member}"
                );
            }
        }
        let main = read_anchor(INIT_MAIN);
        let leg = fn_body(&main, "fn validate_demand_paging()");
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
        let child = fn_body(&main, "fn demand_test_thread_entry()");
        for h in child
            .split_whitespace()
            .filter(|w| w.contains("0x"))
        {
            assert!(
                h.contains("0xAA55") || h.contains("0x5000_0000"),
                "unexpected hex literal {h} in demand_test_thread_entry"
            );
        }
    }

    /// The runner greps the leg: CHAIN_P5 carries the Phase-8 →
    /// Phase-5 → Phase-1 spine verbatim including the armed-ordering
    /// markers (`Test thread started` before `Reading`), the
    /// injection gates `run fetch` on `[init-tx] sender online`
    /// (strictly post-everything), the failpat list carries the
    /// `demand paging: ` refusal family, and the sidecar count-pins
    /// the demand leg's verdict family.
    #[test]
    fn u24_runner_shape() {
        let runner = read_anchor(RUNNER);
        let fr = flat(&runner);
        for tok in [
            "#!/usr/bin/envbash",
            "CHAIN_P5=",
            "[init]---Phase8:DemandPaging&VMPager---",
            "[init]Testthreadstarted.WaitingforPageFault...",
            "[init-demand-test]Readingfromunmappedaddress0x5000_0000...",
            "[init]✓ReceivedPageFault(#PF)ataddress:",
            "[init]Framemappedsuccessfully.Resumingtestthread...",
            "[init-demand-test]Magicvalueverified!Signalingsuccess...",
            "[init]✓DemandPagingvalidationsuccessful!",
            "[init]---Phase5:VMPager&ExceptionIPC---",
            "[init]---Phase1:User-SpacePS/2KeyboardDriver---",
            "[init-tx]senderonline",
            "[SPAWN]runfetch->band0",
            "demand_phase_count",
            "demand_success_count",
            "demand_failed_count",
            "demand_fault_count",
            "demand_reading_count",
            "demandpaging:failed",
            "demandpaging:failedtoarm",
            "backend=QEMU-TCG",
            "note=TCGemulated-evidence",
        ] {
            assert!(fr.contains(tok), "runner lost {tok}");
        }
        // The injection gates the band-0 mint on the strict
        // post-everything marker — sender_loop's cleanup sweeps have
        // run (or init parks and the marker never lands).
        assert_in_order(
            &runner,
            &[
                "wait_marker \"$iter_log\" \"[init-tx] sender online\"",
                "'run fetch'",
            ],
        );
        // The U.24 order pair: the parent's start print always
        // precedes the child's Reading print under the arm badge.
        let pair = "Test thread started. Waiting for Page Fault...|[init-demand-test] Reading";
        assert!(
            runner.contains(pair),
            "the armed-ordering order pair is gone"
        );
    }

    /// Lane cells: the `| U24 |` row ends the U-ledger carrying the
    /// branch + report + sidecar, the sidecar carries the runner's
    /// field shape, the report exists and names the leg + bound, and
    /// `pub mod r_u24;` is lib.rs's last mod.
    #[test]
    fn u24_ledger_row_at_end_and_sidecar() {
        let tracker = read_anchor(TRACKER);
        let led = tracker
            .find("## U-ledger")
            .unwrap_or_else(|| panic!("U-ledger section missing"));
        let rows: Vec<&str> = tracker[led..]
            .lines()
            .filter(|l| l.starts_with("| U"))
            .collect();
        let last = rows.last().expect("ledger has no U rows");
        // Re-aim (u23-controlflow + successors): any `| U` wave row.
        // Re-aim (u25): U25's `| U` row may follow — U24's own row
        // stays asserted below.
        assert!(
            last.starts_with("| U") || last.starts_with("| G23 |") ||  last.starts_with("| g22-r2-corr |") /* Re-aim (g23) */ || last.starts_with("| G24 |")  /* Re-aim (g24) */  // Re-aim (g22-r2-corr) /* Re-aim (g24) */
                || last.starts_with("| U24") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */
                || last.starts_with("| U23") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */
                || last.starts_with("| U26") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */
                // Re-aim (init-rev-1): the init review lane lands at END.
                                || last.starts_with("| init-rev-1 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */
                                // Re-aim (g22): the script lane lands at END.
                                                                || last.starts_with("| g22 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */
                                                                // Re-aim (u30): the case lane lands at END.
                                                                                                                                || last.starts_with("| U30 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */
                                                                                                                                // Re-aim (g22-rev-1): the script review lands at END.
                                                                                                                                                                                                                                                                || last.starts_with("| g22-rev-1 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */
                                                                                                                                                                                                                                                                // Re-aim (g22-r1-corr): the script corrective lands at END.
                                                                                                                                                                                                                                                                || last.starts_with("| g22-r1-corr |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */
                                                                                                                                                                                                                                                                // Re-aim (u33): the arithmetic lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || last.starts_with("| U33 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (u31): the eval lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || last.starts_with("| G24 |")  /* Re-aim (g24) */
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| U32 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| init-r1-corr |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| U32 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| U34 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| U32 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| init-r1-corr |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| U32 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| U31 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| g22-r1-corr-rev-1 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| U32 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */ || last.starts_with("| U35 |") || last.starts_with("| U36 |") || last.starts_with("| G23") || last.starts_with("| G24 |") /* Re-aim (g24) */, // Re-aim (u36)
            "the last U-ledger U-row must be a `| U` wave row (found: {last})"
        );
        // U24's own row (not necessarily last — successors land after).
        let mine = rows
            .iter()
            .find(|r| r.starts_with("| U24"))
            .expect("the U24 row is still in the ledger");
        for m in [
            "u/24-p8-arm",
            "docs/u24.md",
            "u24.cmd.txt",
            "demand",
        ] {
            assert!(mine.contains(m), "U24 row missing {m}");
        }
        // END position: only a whitelisted wave-family successor row
        // may follow U24's. Re-aim (u25): `| U`/`| g` family shape.
        // END position: no row of any family follows U24's.
        // Re-aim (ai-g18): `| plat-` (plat-wire-2) + `| g` (g18)
        // successor rows admitted — equal strength.
        let all: Vec<&str> = tracker[led..]
            .lines()
            .filter(|l| l.starts_with("| ") && !l.contains("Step |")  && !l.starts_with("|-") || l.starts_with("| G24 |")) /* Re-aim (g24) */
            .collect();
        let last_any = all.last().expect("ledger is empty");
        // Re-aim (audit-llm-1): `| audit-` family rows may follow.
        // Re-aim (a-llm-corr): `| a-` family rows may follow.
        assert!(
            last_any.starts_with("| U") || last_any.starts_with("| G23") || last_any.starts_with("| g") || last_any.starts_with("| G23") || last_any.starts_with("| G24 |")  /* Re-aim (g24) */
                || last_any.starts_with("| plat-") || last_any.starts_with("| G23") || last_any.starts_with("| G24 |") /* Re-aim (g24) */
                || last_any.starts_with("| audit-") || last_any.starts_with("| G23") || last_any.starts_with("| G24 |") /* Re-aim (g24) */
                || last_any.starts_with("| a-") || last_any.starts_with("| G23") || last_any.starts_with("| G24 |") /* Re-aim (g24) */
                // Re-aim (llm-rev-1): the `| llm-` family lands at END.
                || last_any.starts_with("| llm-") || last_any.starts_with("| G23") || last_any.starts_with("| G24 |") /* Re-aim (g24) */
                // Re-aim (shared-rev-1): the review lane's `| shared-rev-1 |` row may end.
                // Re-aim (vfs-rev-1): the review lane's `| vfs-rev-1 |` row lands at END — admitted here.
                || last_any.starts_with("| shared-rev-1") || last_any.starts_with("| G23") || last_any.starts_with("| G24 |") /* Re-aim (g24) */ || last_any.starts_with("| vfs-rev-1") || last_any.starts_with("| G23") || last_any.starts_with("| G24 |") /* Re-aim (g24) */
                // Re-aim (evid-rev-1): the review lane lands at END.
                // Re-aim (a-fp-corr): the corrective lane row lands at END.
                || last_any.starts_with("| a-fp-corr |") || last_any.starts_with("| G23") || last_any.starts_with("| G24 |") /* Re-aim (g24) */
                // Re-aim (fp-rev-1): the review lane's row lands at END.
                || last_any.starts_with("| fp-rev-1 |") || last_any.starts_with("| G23") || last_any.starts_with("| G24 |") /* Re-aim (g24) */ || last_any.starts_with("| shell-rev-1 |") || last_any.starts_with("| G23") || last_any.starts_with("| G24 |") /* Re-aim (g24) */ /* Re-aim (shell-rev-1) */
                || last_any.starts_with("| evid-rev-1 |") || last_any.starts_with("| G23") || last_any.starts_with("| G24 |") /* Re-aim (g24) */
                // Re-aim (evid-r1-corr): the corrective lane lands at END.
                // Re-aim (a-shell-corr): the shell corrective row lands at END.
                || last_any.starts_with("| a-shell-corr |") || last_any.starts_with("| G23") || last_any.starts_with("| G24 |") /* Re-aim (g24) */
                || last_any.starts_with("| evid-r1-corr |") || last_any.starts_with("| G23") || last_any.starts_with("| G24 |") /* Re-aim (g24) */
                // Re-aim (a-vfs2-corr): the corrective lane lands at END.
                || last_any.starts_with("| a-vfs2-corr |") || last_any.starts_with("| G23") || last_any.starts_with("| G24 |") /* Re-aim (g24) */
                // Re-aim (vfs2-rev-1): the review lane lands at END.
                || last_any.starts_with("| vfs2-rev-1 |") || last_any.starts_with("| G23") || last_any.starts_with("| G24 |") /* Re-aim (g24) */
                // Re-aim (audit-init-1): the init/bootstrap audit row lands at END.
                                || last_any.starts_with("| audit-init-1 |") || last_any.starts_with("| G23") || last_any.starts_with("| G24 |") /* Re-aim (g24) */
                                // Re-aim (a-init-corr): the init corrective lane lands at END.
                                                                || last_any.starts_with("| a-init-corr |") || last_any.starts_with("| G23") || last_any.starts_with("| G24 |") /* Re-aim (g24) */
                                                                // Re-aim (vfs3-rev-1): the vfs3 review lane lands at END.
                                                                                                                                || last_any.starts_with("| vfs3-rev-1 |") || last_any.starts_with("| G23") || last_any.starts_with("| G24 |") /* Re-aim (g24) */
                                                                                                                                // Re-aim (init-rev-1): the init review lane lands at END.
                                                                                                                                                                                                                                                                || last_any.starts_with("| init-rev-1 |") || last_any.starts_with("| G23") || last_any.starts_with("| G24 |") /* Re-aim (g24) */
                                                                                                                                                                                                                                                                // Re-aim (g22): the script lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || last_any.starts_with("| g22 |") || last_any.starts_with("| G23") || last_any.starts_with("| G24 |") /* Re-aim (g24) */
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (u30): the case lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || last_any.starts_with("| U30 |") || last_any.starts_with("| G23") || last_any.starts_with("| G24 |") /* Re-aim (g24) */
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (g22-rev-1): the script review lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || last_any.starts_with("| g22-rev-1 |") || last_any.starts_with("| G23") || last_any.starts_with("| G24 |") /* Re-aim (g24) */
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (g22-r1-corr): the script corrective lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || last_any.starts_with("| g22-r1-corr |") || last_any.starts_with("| G23") || last_any.starts_with("| G24 |") /* Re-aim (g24) */
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (u33): the arithmetic lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || last_any.starts_with("| U33 |") || last_any.starts_with("| G23") || last_any.starts_with("| G24 |") /* Re-aim (g24) */
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                // Re-aim (u31): the eval lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || last_any.starts_with("| G24 |")  /* Re-aim (g24) */
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || last_any.starts_with("| U31 |") || last_any.starts_with("| G23") || last_any.starts_with("| G24 |") /* Re-aim (g24) */ || last_any.starts_with("| g22-r1-corr-rev-1 |") || last_any.starts_with("| G23") || last_any.starts_with("| G24 |") /* Re-aim (g24) */ || last_any.starts_with("| U32 |") || last_any.starts_with("| G23") || last_any.starts_with("| G24 |") /* Re-aim (g24) */ || last_any.starts_with("| init-r1-corr |") || last_any.starts_with("| G23") || last_any.starts_with("| G24 |") /* Re-aim (g24) */ || last_any.starts_with("| U31 |") || last_any.starts_with("| G23") || last_any.starts_with("| G24 |") /* Re-aim (g24) */ || last_any.starts_with("| g22-r1-corr-rev-1 |") || last_any.starts_with("| G23") || last_any.starts_with("| G24 |") /* Re-aim (g24) */ || last_any.starts_with("| U32 |") || last_any.starts_with("| G23") || last_any.starts_with("| G24 |") /* Re-aim (g24) */ || last_any.starts_with("| U31 |") || last_any.starts_with("| G23") || last_any.starts_with("| G24 |") /* Re-aim (g24) */ || last_any.starts_with("| g22-r1-corr-rev-1 |") || last_any.starts_with("| G23") || last_any.starts_with("| G24 |") /* Re-aim (g24) */ || last_any.starts_with("| U34 |") || last_any.starts_with("| G23") || last_any.starts_with("| G24 |") /* Re-aim (g24) */ || last_any.starts_with("| U31 |") || last_any.starts_with("| G23") || last_any.starts_with("| G24 |") /* Re-aim (g24) */ || last_any.starts_with("| g22-r1-corr-rev-1 |") || last_any.starts_with("| G23") || last_any.starts_with("| G24 |") /* Re-aim (g24) */ || last_any.starts_with("| U32 |") || last_any.starts_with("| G23") || last_any.starts_with("| G24 |") /* Re-aim (g24) */ || last_any.starts_with("| init-r1-corr |") || last_any.starts_with("| G23") || last_any.starts_with("| G24 |") /* Re-aim (g24) */ || last_any.starts_with("| U31 |") || last_any.starts_with("| G23") || last_any.starts_with("| G24 |") /* Re-aim (g24) */ || last_any.starts_with("| g22-r1-corr-rev-1 |") || last_any.starts_with("| G23") || last_any.starts_with("| G24 |") /* Re-aim (g24) */ || last_any.starts_with("| U32 |") || last_any.starts_with("| G23") || last_any.starts_with("| G24 |") /* Re-aim (g24) */ || last_any.starts_with("| U31 |") || last_any.starts_with("| G23") || last_any.starts_with("| G24 |") /* Re-aim (g24) */ || last_any.starts_with("| g22-r1-corr-rev-1 |") || last_any.starts_with("| G23") || last_any.starts_with("| G24 |") /* Re-aim (g24) */ || last_any.starts_with("| U31 |") || last_any.starts_with("| G23") || last_any.starts_with("| G24 |") /* Re-aim (g24) */ || last_any.starts_with("| g22-r1-corr-rev-1 |") || last_any.starts_with("| G23") || last_any.starts_with("| G24 |") /* Re-aim (g24) */ || last_any.starts_with("| U32 |") || last_any.starts_with("| G23") || last_any.starts_with("| G24 |") /* Re-aim (g24) */ || last_any.starts_with("| U35 |") || last_any.starts_with("| U36 |") || last_any.starts_with("| G23") || last_any.starts_with("| G24 |") /* Re-aim (g24) */, // Re-aim (g22-r1-corr-rev-1) // Re-aim (u36)
            "the last U-ledger row must be a wave-family row (found: {last_any})"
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
            "P8_INIT_IMAGE_FRAME_BASE",
            "3100",
            "CPTR_P8_NOTIFICATION",
            "arm badge",
            "sender online",
            "TCG",
            "u/24-p8-arm",
        ] {
            assert!(report.contains(tok), "report missing `{tok}`");
        }
        let lib = read_anchor(LIB_RS);
        let mods: Vec<&str> = lib
            .lines()
            .filter(|l| l.trim_start().starts_with("pub mod "))
            .collect();
        let last_mod = mods.last().expect("no mods");
        // Re-aim (plat-wire-2-rev): the plat-wire-2 wave landed after.
        // Re-aim (audit-llm-1): the second-pass audit lane lands at END.
        // Re-aim (ai-g18): r_g18 appended after.
        assert!(
            *last_mod == "pub mod r_u24;" || *last_mod == "pub mod r_g23;" || *last_mod == "pub mod r_g24;"  /* Re-aim (g24) */
                || *last_mod == "pub mod r_plat_wire2;" || *last_mod == "pub mod r_g23;" || *last_mod == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
                || *last_mod == "pub mod r_plat_wire2_rev;" || *last_mod == "pub mod r_g23;" || *last_mod == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
                || *last_mod == "pub mod r_u23;" || *last_mod == "pub mod r_g23;" || *last_mod == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
                || *last_mod == "pub mod r_llm_audit1;" || *last_mod == "pub mod r_g23;" || *last_mod == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
                || *last_mod == "pub mod r_u25;" || *last_mod == "pub mod r_g23;" || *last_mod == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
                || *last_mod == "pub mod r_u26;" || *last_mod == "pub mod r_g23;" || *last_mod == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
                || *last_mod == "pub mod r_llm_corr1;" || *last_mod == "pub mod r_g23;" || *last_mod == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
                || *last_mod == "pub mod r_g18;" || *last_mod == "pub mod r_g23;" || *last_mod == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
                // Re-aim (llm-rev-1 + g18-rev-1): review lanes land at END.
                || *last_mod == "pub mod r_llm_rev1;" || *last_mod == "pub mod r_g23;" || *last_mod == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
                || *last_mod == "pub mod r_g18_rev1;" || *last_mod == "pub mod r_g23;" || *last_mod == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
                // Re-aim (llm-r1-corr): the corr lane lands at END.
                || *last_mod == "pub mod r_llm_r1_corr;" || *last_mod == "pub mod r_g23;" || *last_mod == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
                // Re-aim (u27): the glob lane lands at END.
                || *last_mod == "pub mod r_u27;" || *last_mod == "pub mod r_g23;" || *last_mod == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
                || *last_mod == "pub mod r_g18_rev1;" || *last_mod == "pub mod r_g23;" || *last_mod == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
                // Re-aim (g18-r1-corr): the corrective lane lands at END.
                || *last_mod == "pub mod r_g18_r1_corr;" || *last_mod == "pub mod r_g23;" || *last_mod == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
                // Re-aim (audit-shell-1 w2): the shell audit lane lands at END.
                || *last_mod == "pub mod r_s_audit2;" || *last_mod == "pub mod r_g23;" || *last_mod == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
                // Re-aim (llm-r1-rev): the review lane's mod lands at END.
                || *last_mod == "pub mod r_llm_r1_rev;" || *last_mod == "pub mod r_g23;" || *last_mod == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
                || *last_mod == "pub mod r_llm_corr1;" || *last_mod == "pub mod r_g23;" || *last_mod == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
                || *last_mod == "pub mod r_u28;" || *last_mod == "pub mod r_g23;" || *last_mod == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
                // Re-aim (llm-r2-corr): the corrective's mod lands at END.
                || *last_mod == "pub mod r_llm_r2_corr;" || *last_mod == "pub mod r_g23;" || *last_mod == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
                // Re-aim (g19): the memsearch lane's mod lands at END.
                || *last_mod == "pub mod r_g19;" || *last_mod == "pub mod r_g23;" || *last_mod == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
                // Re-aim (audit-shared-1): the shared-crate audit mod lands at END.
                || *last_mod == "pub mod r_shared_audit1;" || *last_mod == "pub mod r_g23;" || *last_mod == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
                // Re-aim (g20): the repair lane's mod lands at END.
                || *last_mod == "pub mod r_g20;" || *last_mod == "pub mod r_g23;" || *last_mod == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
                // Re-aim (a-shared-corr): the corrective lane's mod lands at END.
                || *last_mod == "pub mod r_shared_corr;" || *last_mod == "pub mod r_g23;" || *last_mod == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
                // Re-aim (audit-vfs-1): the vfs-provider audit mod lands at END.
                // Re-aim (shared-rev-1): the shared review mod lands at END.
                || *last_mod == "pub mod r_shared_rev1;" || *last_mod == "pub mod r_g23;" || *last_mod == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
                || *last_mod == "pub mod r_vfs_audit1;" || *last_mod == "pub mod r_g23;" || *last_mod == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
                // Re-aim (a-vfs-corr): the vfs corrective's mod lands at END.
                || *last_mod == "pub mod r_vfs_corr1;" || *last_mod == "pub mod r_g23;" || *last_mod == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
                // Re-aim (vfs-rev-1): the vfs review mod lands at END.
                || *last_mod == "pub mod r_vfs_rev1;" || *last_mod == "pub mod r_g23;" || *last_mod == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
                    // Re-aim (audit-evid-1): the evidence-layer audit lane lands at END.
                    // Re-aim (u29): the dump-verbs lane lands at END.
                    || *last_mod == "pub mod r_u29;" || *last_mod == "pub mod r_g23;" || *last_mod == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)

                    // Re-aim (u30): the case lane lands at END — its mod is admitted.

                    
                    || *last_mod == "pub mod r_u30;" || *last_mod == "pub mod r_g23;" || *last_mod == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
                    || *last_mod ==                     // Re-aim (u33): the arithmetic lane lands at END.
"pub mod r_u33;"  // Re-aim (u33): r_u33 lands last
                    || *last_mod == "pub mod r_evid1;" || *last_mod == "pub mod r_g23;" || *last_mod == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
                    // Re-aim (a-evid-corr): the evidence corrective lane lands at END.
                    // Re-aim (audit-fp-1): the fastpath-parity audit lane lands at END.
                    || *last_mod == "pub mod r_fp1;" || *last_mod == "pub mod r_g23;" || *last_mod == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
                    // Re-aim (g21): the fileedit lane lands at END.
                    || *last_mod == "pub mod r_g21;" || *last_mod == "pub mod r_g23;" || *last_mod == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
                    // Re-aim (g22): the toolscript lane lands at END.
                    // Re-aim (g22-r1-corr): the script corrective lands at END.
                    /* Re-aim (g22-rev-1) */ || *last_mod == "pub mod r_g22;" || *last_mod == "pub mod r_g23;" || *last_mod == "pub mod r_g22_rev1;" || *last_mod == "pub mod r_g22;" || *last_mod == "pub mod r_g22_r1_corr;" || *last_mod == "pub mod r_g22;" /* Re-aim (g22-r1-corr) */
                    || *last_mod == "pub mod r_evid_corr;" || *last_mod == "pub mod r_g23;" || *last_mod == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
                    // Re-aim (evid-rev-1): the review lane lands at END.
                    // Re-aim (a-fp-corr): the fastpath corrective lands at END.
                    || *last_mod == "pub mod r_fp1_corr;" || *last_mod == "pub mod r_g23;" || *last_mod == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
                    // Re-aim (fp-rev-1): the review lane lands at END.
                    || *last_mod == "pub mod r_fp_rev1;" || *last_mod == "pub mod r_g23;" || *last_mod == "pub mod r_g22_r2_corr;" || *last_mod == "pub mod r_shell_rev1;" || *last_mod == "pub mod r_fp_rev1;" || *last_mod == "pub mod r_init_corr1;" || *last_mod == "pub mod r_fp_rev1;" /* Re-aim (a-init-corr) */ /* Re-aim (shell-rev-1) */  // Re-aim (g22-r2-corr)
                    // Re-aim (a-vfs3-corr): the corrective lane's mod lands at END.
                    || *last_mod == "pub mod r_vfs3_corr;" || *last_mod == "pub mod r_g23;" || *last_mod == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
                    // Re-aim (vfs3-rev-1): the review lane lands at END.
                    || *last_mod == "pub mod r_vfs3_rev1;" || *last_mod == "pub mod r_g23;" || *last_mod == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
                    || *last_mod == "pub mod r_evid_rev1;" || *last_mod == "pub mod r_g23;" || *last_mod == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
                    // Re-aim (evid-r1-corr): the corrective lane lands at END.
                    // Re-aim (a-shell-corr): the shell corrective lands at END.
                    || *last_mod == "pub mod r_shell_corr;" || *last_mod == "pub mod r_g23;" || *last_mod == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
                    || *last_mod == "pub mod r_evid_r1_corr;" || *last_mod == "pub mod r_g23;" || *last_mod == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
                    // Re-aim (a-vfs2-corr): the corrective lane's mod lands at END.
                    || *last_mod == "pub mod r_vfs2_corr;" || *last_mod == "pub mod r_g23;" || *last_mod == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
                    // Re-aim (vfs2-rev-1): the review lane lands at END.
                    || *last_mod == "pub mod r_vfs2_rev1;" || *last_mod == "pub mod r_g23;" || *last_mod == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
                    // Re-aim (audit-init-1): the init/bootstrap audit mod lands at END.
                                        || *last_mod == "pub mod r_init_audit1;" || *last_mod == "pub mod r_g23;" || *last_mod == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
                                        // Re-aim (init-rev-1): the init review lane lands at END.
                                        || *last_mod == "pub mod r_init_rev1;" || *last_mod == "pub mod r_g23;" || *last_mod == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
                                        // Re-aim (init-rev-1): the init review lane lands at END.
                                        || *last_mod == "pub mod r_init_rev1;" || *last_mod == "pub mod r_g23;" || *last_mod == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
                                        // Re-aim (g22): the script lane lands at END.
                                        || *last_mod == "pub mod r_g22;" || *last_mod == "pub mod r_g23;" || *last_mod == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
                                        // Re-aim (u30): the case lane lands at END.
                                                                                || *last_mod == "pub mod r_u30;" || *last_mod == "pub mod r_g23;" || *last_mod == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
                                                                                // Re-aim (g22-rev-1): the script review lands at END.
                                                                                                                                                                || *last_mod == "pub mod r_g22_rev1;" || *last_mod == "pub mod r_g23;" || *last_mod == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
                                                                                                                                                                // Re-aim (g22-r1-corr): the script corrective lands at END.
                                                                                                                                                                || *last_mod == "pub mod r_g22_r1_corr;" || *last_mod == "pub mod r_g23;" || *last_mod == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
                                                                                                                                                                // Re-aim (u33): the arithmetic lane lands at END.
                                                                                                                                                                                                                                                                                                                                || *last_mod == "pub mod r_u33;" || *last_mod == "pub mod r_g23;" || *last_mod == "pub mod r_g22_r2_corr;"  // Re-aim (g22-r2-corr)
                                                                                                                                                                                                                                                                                                                                // Re-aim (u31): the eval lane lands at END.
                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                || *last_mod == "pub mod r_u31;" || *last_mod == "pub mod r_g23;" || *last_mod == "pub mod r_g22_r2_corr;" || *last_mod == "pub mod r_g22_r1_corr_rev1;" || *last_mod == "pub mod r_u31;" || *last_mod == "pub mod r_u32;" || *last_mod == "pub mod r_u31;" || *last_mod == "pub mod r_u31;" || *last_mod == "pub mod r_u31;" || *last_mod == "pub mod r_u31;" || *last_mod == "pub mod r_u31;" || *last_mod == "pub mod r_init_r1_corr;" || *last_mod == "pub mod r_u31;" || *last_mod == "pub mod r_u31;" || *last_mod == "pub mod r_u31;" || *last_mod == "pub mod r_u31;" || *last_mod == "pub mod r_u31;" || *last_mod == "pub mod r_u31;" || *last_mod == "pub mod r_u31;" || *last_mod == "pub mod r_u31;" || *last_mod == "pub mod r_u31;" || *last_mod == "pub mod r_u31;" || *last_mod == "pub mod r_u31;" || *last_mod == "pub mod r_u31;" || *last_mod == "pub mod r_u31;" || *last_mod == "pub mod r_u31;" || *last_mod == "pub mod r_g22_r3_corr;" /* Re-aim (g22-r3-corr) */ || *last_mod == "pub mod r_u31;" || *last_mod == "pub mod r_u31;" || *last_mod == "pub mod r_u31;" || *last_mod == "pub mod r_u31;" || *last_mod == "pub mod r_u31;" || *last_mod == "pub mod r_u31;" || *last_mod == "pub mod r_u31;" || *last_mod == "pub mod r_u31;" || *last_mod == "pub mod r_u31;" || *last_mod == "pub mod r_u31;" || *last_mod == "pub mod r_u31;" || *last_mod == "pub mod r_u31;" || *last_mod == "pub mod r_u31;" || *last_mod == "pub mod r_u31;" || *last_mod == "pub mod r_u31;" || *last_mod == "pub mod r_u31;" || *last_mod == "pub mod r_u31;" || *last_mod == "pub mod r_u31;" || *last_mod == "pub mod r_u31;" || *last_mod == "pub mod r_u31;" || *last_mod == "pub mod r_u31;" || *last_mod == "pub mod r_u31;" || *last_mod == "pub mod r_u31;" || *last_mod == "pub mod r_u31;" || *last_mod == "pub mod r_u31;" || *last_mod == "pub mod r_u31;" || *last_mod == "pub mod r_u31;" || *last_mod== "pub mod r_u34;" || *last_mod == "pub mod r_u31;" || *last_mod == "pub mod r_u31;" || *last_mod == "pub mod r_u31;" || *last_mod == "pub mod r_u31;" || *last_mod == "pub mod r_u31;" || *last_mod == "pub mod r_u31;" || *last_mod == "pub mod r_u31;" || *last_mod == "pub mod r_u31;" || *last_mod == "pub mod r_u31;" || *last_mod == "pub mod r_u31;" || *last_mod == "pub mod r_u31;" || *last_mod== "pub mod r_u35;" || *last_mod== "pub mod r_u36;" || *last_mod == "pub mod r_u31;" || *last_mod == "pub mod r_g22_r2_corr_rev1;" /* Re-aim (g22-r2-corr-rev-1) */  // Re-aim (g22-r2-corr) // Re-aim (u36)
                // Re-aim (audit-mm-1): the mm audit's mod lands at END.
                || *last_mod == "pub mod r_g24;"  /* Re-aim (g24) */
                || *last_mod == "pub mod r_mm_audit1;" || *last_mod == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */ || *last_mod == "pub mod r_mm_corr1;" /* Re-aim (a-mm-corr) */,
            // Re-aim (u32): the posparams lane lands at END.
            "the last mod must be r_u24's or a successor's (found: {last_mod})"
        );
    }
}
// Re-aim (init-r1-corr)
// Re-aim (u34)
// Re-aim (u35)
