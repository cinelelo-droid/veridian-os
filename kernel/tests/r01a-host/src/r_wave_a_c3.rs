//! `r_wave_a_c3` — lane `feat/wave-a-c3` (wave-a-c3): Wave A step 3 of
//! the init-slim map (`docs/plans/WAVE-A-INIT-SLIM-MAP.md` §6 step 3).
//! A-c3 moves the `sender_loop` validate gauntlet + the role twins
//! (`receiver_loop`/`r01c2_receiver_loop`/`r01c2_worker_loop`,
//! `r01c2_sender_loop`, `setup_bootstrap_ipc_endpoint`, every
//! `validate_*` leg, the AI-daemon and the demand/pager test threads)
//! out of `init/src/main.rs` into `bootcheck/src/gauntlet.rs` — marker
//! strings byte-identical. init's `_start` tail becomes
//! provision -> arm-door -> ready-sentinel -> idle: init mints the
//! evidence authority caps into bootcheck's child root
//! (`provision_bootcheck_authority`), arms the spawn door, then posts
//! `BOOTCHECK_READY_SLOT` (`signal_bootcheck_ready`) so the gauntlet
//! never outruns boot — `bootcheck/src/main.rs` spins on the sentinel
//! before calling `run_gauntlet`. The multi-process leg stays parked
//! in init, fused to the `registry_srv` in-image twin until a later
//! step (map §7).
//! `| wave-a-c3 |` is the `## U-ledger` END row and
//! `kernel/logs/solo-integration/wave_a_c3.cmd.txt` holds the
//! verbatim gate tails.

#[cfg(test)]
mod tests {
    use crate::source_pins::read_anchor;
    use crate::successor_admits;

    const INIT_MAIN: &str = "init/src/main.rs";
    const GAUNTLET: &str = "bootcheck/src/gauntlet.rs";
    const BOOTCHECK_MAIN: &str = "bootcheck/src/main.rs";
    const SLOT_LAYOUT: &str = "shared/src/slot_layout.rs";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const DOC: &str = "docs/tracku/WAVE-A-C3.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/wave_a_c3.cmd.txt";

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
            "\nunsafe fn ",
            "\npub unsafe fn ",
            "\npub extern ",
            "\nimpl ",
            "\nmod ",
            "\nstatic ",
            "\nconst ",
        ] {
            if let Some(i) = rest[1..].find(marker) {
                end = end.min(i + 1);
            }
        }
        &rest[..end]
    }

    /// init/src/main.rs line census re-derived through the central
    /// table — no literal disjunct.
    #[test]
    fn init_main_census() {
        let n = read_anchor(INIT_MAIN).lines().count();
        assert_eq!(
            n,
            crate::expected_count(INIT_MAIN),
            "init/src/main.rs LoC drifted ({n})"
        );
    }

    /// The gauntlet surface is gone from init: sender loops, role
    /// twins, the bootstrap endpoint setup, and every validate leg.
    /// init keeps `_start`'s spawn spine and the parked multi-process
    /// block fused to registry_srv.
    #[test]
    fn gauntlet_left_init() {
        let main = read_anchor(INIT_MAIN);
        for gone in [
            "fn sender_loop(",
            "fn r01c2_sender_loop(",
            "fn receiver_loop(",
            "fn r01c2_receiver_loop(",
            "fn r01c2_worker_loop(",
            "fn setup_bootstrap_ipc_endpoint(",
            "fn validate_demand_paging(",
            "fn validate_vm_pager_exception_ipc(",
            "fn validate_keyboard_driver(",
            "fn ai_daemon_entry(",
            "fn demand_test_thread_entry(",
            "fn r01b3_recv_with_output(",
            "\"[init-tx] sender online",
        ] {
            assert!(
                !main.contains(gone),
                "init/src/main.rs still carries gauntlet `{gone}`"
            );
        }
        // The production spine stays put.
        // Re-aim (wave-a-c5): `mod registry_srv;` and the parked
        // `fn validate_multi_process(` left too — the twin + leg moved
        // to bootcheck wholesale (bootcheck/src/payload_registry.rs +
        // the unconditional Phase-6 arm).
        for kept in [
            "fn provision_bootcheck_authority(",
            "fn signal_bootcheck_ready(",
            "pm_delegation::spawn_pm(&archive)", // Re-aim (pm-domain): pm spawn replaces the door arm
            "for spec in crate::loader::DRIVER_DOMAINS",
            "mod loader;",
            "mod pm_delegation;", // Re-aim (pm-domain)
        ] {
            assert!(
                main.contains(kept),
                "init/src/main.rs lost `{kept}`"
            );
        }
    }

    /// The gauntlet landed in bootcheck verbatim: function signatures,
    /// leg order inside `sender_loop`, and the byte-identical marker
    /// strings the host pins and TCG chains grep for.
    #[test]
    fn gauntlet_in_bootcheck_verbatim() {
        let g = read_anchor(GAUNTLET);
        for needle in [
            "fn sender_loop(",
            "fn r01c2_sender_loop(",
            "fn receiver_loop(",
            "fn r01c2_receiver_loop(",
            "fn r01c2_worker_loop(",
            "fn setup_bootstrap_ipc_endpoint(",
            "fn validate_demand_paging(",
            "fn validate_vm_pager_exception_ipc("
            ,
            "fn validate_keyboard_driver(",
            "fn ai_daemon_entry(",
            "fn demand_test_thread_entry(",
            "fn r01b3_recv_with_output(",
        ] {
            assert!(
                g.contains(needle),
                "bootcheck/src/gauntlet.rs missing `{needle}`"
            );
        }
        // Marker parity — every serial marker the pins/TCG chains grep
        // survives the move byte-identical (prefixes kept per the map).
        for marker in [
            "\"[init-tx] sender online\\n\"",
            "[init] --- Phase 5",
            "[init] --- Phase 8",
            "[init-demand-test]",
            "[init-pager-test]",
            "[init] demand paging: ",
            "[init-ioport]",
            "[init-rx]",
        ] {
            assert!(
                g.contains(marker),
                "gauntlet lost marker `{marker}`"
            );
        }
        // Leg order inside sender_loop is unchanged.
        let fsl = fn_body(&g, "fn sender_loop(");
        assert_in_order(
            fsl,
            &[
                "if !validate_demand_paging()",
                "if !validate_vm_pager_exception_ipc()",
                "if !validate_keyboard_driver()",
                "print(\"[init-tx] sender online\\n\")",
            ],
        );
    }

    /// init's `_start` tail: provision the bootcheck authority -> arm
    /// the spawn door -> post the ready sentinel -> idle. The sentinel
    /// mint strictly follows `arm_spawn_door` so bootcheck's gauntlet
    /// never outruns the boot spawn ordering.
    /// Re-aim (pm-failure-domain): the bare yield spin became the pm
    /// watch — `watch_pm()` is the terminal loop (it yields internally).
    #[test]
    fn init_start_tail_is_provision_arm_ready_idle() {
        let main = read_anchor(INIT_MAIN);
        let start = fn_body(&main, "pub extern \"C\" fn _start(");
        // _start's tail — the final production spine.
        assert_in_order(
            start,
            &[
                "for spec in crate::loader::DRIVER_DOMAINS",
                "pm_delegation::spawn_pm(&archive)", // Re-aim (pm-domain): pm spawns before bootcheck's authority lands
                "provision_bootcheck_authority(arg0 == 3)",
                "signal_bootcheck_ready()",
                "pm_delegation::watch_pm();", // Re-aim (pm-failure-domain): idle loop -> pm watch
            ],
        );
        // The sentinel mint is strictly post-door.
        let tail = start
            .find("pm_delegation::spawn_pm(&archive);")
            .expect("spawn_pm call missing"); // Re-aim (pm-domain): the sentinel mint is strictly post-pm-spawn
        assert!(
            start[tail..].contains("signal_bootcheck_ready();"),
            "ready sentinel mint is not post-door"
        );
    }

    /// bootcheck actually runs the gauntlet: `rust_entry` waits on the
    /// ready sentinel, spawns the role twins, then enters
    /// `run_gauntlet` — cfg-split between `sender_loop` and
    /// `r01c2_sender_loop` exactly like init's old dispatch.
    #[test]
    fn bootcheck_runs_the_gauntlet() {
        let m = read_anchor(BOOTCHECK_MAIN);
        let entry = fn_body(&m, "pub extern \"C\" fn rust_entry()");
        assert_in_order(
            entry,
            &[
                "print(\"[bootcheck] up\\n\")",
                "wait_for_provisioning();",
                "cap_present(BOOTCHECK_R01B3_MODE_SLOT)",
                "provision_inventory_scratch()",
                "setup_bootstrap_ipc_endpoint()",
                "spawn_role_twins();",
                "run_gauntlet(endpoint_cptr)",
            ],
        );
        for needle in [
            "#[cfg(feature = \"r01c2-runtime\")]\nfn run_gauntlet(endpoint_cptr: u64) -> ! {\n    r01c2_sender_loop(endpoint_cptr)",
            "#[cfg(not(feature = \"r01c2-runtime\"))]\nfn run_gauntlet(endpoint_cptr: u64) -> ! {\n    sender_loop(endpoint_cptr)",
        ] {
            assert!(m.contains(needle), "bootcheck main missing `{needle}`");
        }
        // The sentinel wait spins on cap presence — no marker, no print.
        let wait = fn_body(&m, "fn wait_for_provisioning()");
        assert!(wait.contains("cap_present("), "sentinel spin is gone");
    }

    /// The sentinel contract: slot constants live in the shared slot
    /// layout; init mints them into bootcheck's child root by DRIVER
    /// spec lookup; bootcheck observes via `cap_present`.
    #[test]
    fn sentinel_slots_in_shared_layout() {
        let s = read_anchor(SLOT_LAYOUT);
        for c in [
            "BOOTCHECK_READY_SLOT",
            "BOOTCHECK_R01B3_MODE_SLOT",
            "BOOTCHECK_PROBE_SCRATCH_SLOT",
            "BOOTCHECK_RX_TWIN_TCB_SLOT",
            "BOOTCHECK_WORKER_TWIN_TCB_SLOT",
            "BOOTCHECK_IOPORT_SLOT",
            "BOOTCHECK_INTERRUPT_SLOT",
            "BOOTCHECK_MMIO_RESERVED_SLOT",
            "BOOTCHECK_FRAME_UNTYPED_SLOT",
            "BOOTCHECK_POLICY_SLOT",
        ] {
            assert!(s.contains(c), "slot_layout missing `{c}`");
        }
        let main = read_anchor(INIT_MAIN);
        let prov = fn_body(&main, "fn provision_bootcheck_authority(");
        for needle in [
            "spec.elf_name == \"bootcheck.elf\"",
            "BOOTCHECK_IOPORT_SLOT",
            "BOOTCHECK_INTERRUPT_SLOT",
            "BOOTCHECK_MMIO_RESERVED_SLOT",
            "BOOTCHECK_FRAME_UNTYPED_SLOT",
            "BOOTCHECK_POLICY_SLOT",
            "BOOTCHECK_R01B3_MODE_SLOT",
        ] {
            assert!(prov.contains(needle), "provisioning lost `{needle}`");
        }
        let ready = fn_body(&main, "fn signal_bootcheck_ready()");
        assert!(
            ready.contains("BOOTCHECK_READY_SLOT") && ready.contains("cnode_mint("),
            "ready sentinel mint is gone"
        );
    }

    /// r01c2-runtime moved with the code: bootcheck declares the
    /// feature and every runner that forwards `--init-features
    /// r01c2-runtime` now also forwards it to the bootcheck build.
    #[test]
    fn r01c2_feature_forwarding() {
        let cargo = read_anchor("bootcheck/Cargo.toml");
        assert!(
            cargo.contains("r01c2-runtime = []"),
            "bootcheck Cargo.toml missing the r01c2-runtime feature"
        );
        for runner in [
            "tools/run-u22-tcg.sh",
            "tools/run-u24-tcg.sh",
            "tools/run-r21-2-tcg.sh",
            "tools/run-userland-tcg.sh",
            "tools/release.sh",
        ] {
            let r = read_anchor(runner);
            assert!(
                r.contains("r01c2-runtime") && r.contains("bootcheck"),
                "{runner} lost the bootcheck r01c2-runtime forwarding"
            );
        }
        // u22/u24 stage the bootcheck member in their bespoke tars.
        for runner in ["tools/run-u22-tcg.sh", "tools/run-u24-tcg.sh"] {
            let r = read_anchor(runner);
            assert!(
                r.contains("shell fetch bootcheck pm; do"), // Re-aim (pm-domain): pm.elf stages in every member loop
                "{runner} lost the bootcheck tar member"
            );
        }
    }

    /// Re-aim (wave-a-c5): the registry twin + the parked
    /// multi-process leg moved to bootcheck wholesale — the module
    /// is `bootcheck::payload_registry` (`.registry_srv.text` in
    /// agent.ld), the helpers live in the gauntlet, and the leg runs
    /// unconditionally at its Phase-6 position.
    #[test]
    fn registry_twin_and_parked_leg_stay() {
        let main = read_anchor(INIT_MAIN);
        for needle in [
            "mod registry_srv;",
            "registry_srv::registry_payload_start_addr()",
            "registry_srv::registry_server_entry_addr()",
            "fn validate_multi_process(",
            "fn cleanup_multi_process_resources(",
            "unsafe fn copy_page(",
            "fn init_image_page_count()",
            "fn map_init_image_into_vspace(",
            "fn revoke_init_image_frames(",
        ] {
            assert!(!main.contains(needle), "init kept `{needle}`");
        }
        // The leg's live arm replaced the parked comment.
        let g = read_anchor(GAUNTLET);
        for needle in [
            "fn validate_multi_process(",
            "fn cleanup_multi_process_resources(",
            "unsafe fn copy_page(",
            "fn init_image_page_count()",
            "fn map_init_image_into_vspace(",
            "fn revoke_init_image_frames(",
            "if !validate_multi_process()",
            "registry_payload_start_addr()",
            "registry_server_entry_addr()",
        ] {
            assert!(g.contains(needle), "gauntlet missing `{needle}`");
        }
    }

    /// The lane's own bookkeeping: doc, sidecar, ledger END row,
    /// lib.rs END decl, successor_admits MODS/ROWS.
    #[test]
    fn bookkeeping_and_ledger() {
        let doc = read_anchor(DOC);
        for needle in [
            "wave-a-c3",
            "gauntlet",
            "bootcheck",
            "sender_loop",
            "r01c2",
            "BOOTCHECK_READY_SLOT",
            "byte-identical",
            "1035",
        ] {
            assert!(doc.contains(needle), "WAVE-A-C3.md missing `{needle}`");
        }
        let sidecar = read_anchor(SIDECAR);
        assert!(
            sidecar.contains("test result: ok"),
            "sidecar missing the host-suite tail"
        );
        let tracker = read_anchor(TRACKER);
        let last = tracker
            .lines()
            .filter(|l| l.starts_with("| "))
            .last()
            .expect("ledger has no rows");
        // Re-aim (merge door2-r1-corr): later lanes append below;
        // presence is the invariant, last-ness belongs to the newest row.
        // Re-aim (wave-a-c4): admitted-successor fallback stands (also below).

        assert!(
            tracker.contains("| wave-a-c3 |"),
            "wave-a-c3 ledger row missing"

        );
        let lib = read_anchor(LIB_RS);
        let last_mod = lib
            .lines()
            .filter(|l| l.starts_with("pub mod "))
            .last()
            .expect("no mod decls");
        assert!(
            last_mod.trim() == "pub mod r_wave_a_c3;"
                || crate::successor_admits(last_mod.trim()),
            "lib.rs END decl is neither r_wave_a_c3 nor a later admitted lane"

        );
        assert!(
            successor_admits("pub mod r_wave_a_c3;"),
            "MODS missing self"
        );
        assert!(successor_admits("| wave-a-c3 |"), "ROWS missing self");
    }

    /// The lane's re-aim census — every marker the lane planted in
    /// pre-existing pins, per file, exact.
    #[test]
    fn reaim_census() {
        let expected: &[(&str, usize)] = &[
            ("kernel/tests/r01a-host/src/lib.rs", 4),
            ("kernel/tests/r01a-host/src/g6_migrator.rs", 1),
            ("kernel/tests/r01a-host/src/r28_7.rs", 1),
            ("kernel/tests/r01a-host/src/r_audit_door1.rs", 1),
            ("kernel/tests/r01a-host/src/r_class_audit2.rs", 1),
            ("kernel/tests/r01a-host/src/r_u22.rs", 6),
            ("kernel/tests/r01a-host/src/r_u24.rs", 1),
            ("kernel/tests/r01a-host/src/r_urt_r1_corr.rs", 2),
            ("kernel/tests/r01a-host/src/r_urt_rev1.rs", 1),
            ("kernel/tests/r01a-host/src/r_wave_a_c1.rs", 2),
            ("kernel/tests/r01a-host/src/r_wave_a_c2.rs", 4),
        ];
        for (path, n) in expected {
            let text = read_anchor(path);
            assert_eq!(
                text.matches("Re-aim (wave-a-c3)").count(),
                *n,
                "{path} Re-aim (wave-a-c3) count drifted"
            );
        }
    }
}
