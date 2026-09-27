//! `r_wave_a_c2` — lane `feat/wave-a-c2` (wave-a-c2): Wave A step 2 of
//! the init-slim map (`docs/plans/WAVE-A-INIT-SLIM-MAP.md` §6 step 2).
//! A-c2 moves the in-image test twin payloads — the `.echo_srv.text`,
//! `.shmem_srv.text`, `.console_srv.text` and `.shell.text` code+data
//! sections, the memset/memcpy shims inside `.echo_srv.text`, the shared
//! shmem layout/asm helpers, and the `*_payload_*_addr`/`*_entry_addr`
//! sym-asm helpers — out of `init/src/main.rs` into the bootcheck crate
//! as feature-gated lib modules (`bootcheck = { features = ["payloads"] }`
//! on init's dep edge only, so `bootcheck.elf` stays the a-c1 skeleton).
//! init keeps the `_start` spine and all staging machinery; the
//! `.x.text` items still land inside `init.elf` because
//! `#[link_section]` travels with the code.
//! `| wave-a-c2 |` is the `## U-ledger` END row and
//! `kernel/logs/solo-integration/wave_a_c2.cmd.txt` holds the
//! verbatim gate tails.

#[cfg(test)]
mod tests {
    use crate::source_pins::{read_anchor, repo_root};
    use crate::successor_admits;

    const INIT_MAIN: &str = "init/src/main.rs";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const DOC: &str = "docs/tracku/WAVE-A-C2.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/wave_a_c2.cmd.txt";

    const PAYLOAD_FILES: [&str; 5] = [
        "bootcheck/src/payload_common.rs",
        "bootcheck/src/payload_echo.rs",
        "bootcheck/src/payload_shmem.rs",
        "bootcheck/src/payload_console.rs",
        "bootcheck/src/payload_shell.rs",
    ];

    /// The bootcheck crate gains a no_std lib root exporting the four
    /// payload modules + the shared-helper module.
    /// Re-aim (wave-a-c3): bootcheck owns the validate gauntlet now —
    /// the `payloads` feature gate is gone (the lib is unconditional)
    /// and init's dep edge is a plain path dep; the `r01c2-runtime`
    /// feature is declared for the TCG forwarding arms.
    #[test]
    fn bootcheck_lib_surface() {
        let lib = read_anchor("bootcheck/src/lib.rs");
        assert!(lib.contains("#![no_std]"), "bootcheck lib is not no_std");
        for m in [
            "payload_common",
            "payload_echo",
            "payload_shmem",
            "payload_console",
            "payload_shell",
        ] {
            assert!(
                lib.contains(&format!("pub mod {m};")),
                "bootcheck lib.rs missing `{m}`"
            );
            assert!(
                !lib.contains(&format!(
                    "#[cfg(feature = \"payloads\")]\npub mod {m};"
                )),
                "bootcheck lib.rs kept a payloads gate on `{m}`"
            );
        }
        let cargo = read_anchor("bootcheck/Cargo.toml");
        assert!(
            !cargo.contains("payloads"),
            "payloads feature must be gone"
        );
        assert!(
            cargo.contains("r01c2-runtime = []"),
            "r01c2-runtime feature missing"
        );
        // The driver's own build does not light the feature.
        assert!(
            !cargo.contains("[features]\ndefault"),
            "features must not be defaulted on"
        );
        // Re-aim (wave-a-c5): the dep edge itself is gone — the
        // parked multi-process leg + registry twin moved to bootcheck
        // wholesale and init links no payload modules anymore.
        let init_cargo = read_anchor("init/Cargo.toml");
        assert!(
            !init_cargo.contains("bootcheck"),
            "init Cargo.toml still links the bootcheck lib"
        );
    }

    /// init/src/main.rs keeps none of the moved items: no twin payload
    /// sections, no memset/memcpy shims, no `*_entry` no-mangle
    /// payloads, no `*_payload_*_addr` definitions — only the five
    /// `use bootcheck::payload_*::*;` glob imports carry the names in.
    #[test]
    fn init_main_dropped_the_payloads() {
        let main = read_anchor(INIT_MAIN);
        for gone in [
            ".echo_srv.text",
            ".shmem_srv.text",
            ".console_srv.text",
            ".shell.text",
            "fn memset(",
            "fn memcpy(",
            "fn echo_server_entry(",
            "fn shmem_server_entry(",
            "fn console_server_entry(",
            "extern \"C\" fn shell_entry(",
            "fn echo_srv_recv_word(",
            "fn console_server_main(",
            "fn shell_main(",
            "fn shmem_server_main(",
            "fn echo_server_main(",
            "fn execute_command(",
            "fn console_draw_glyph(",
            "fn con_srv_online_ptr(",
            "fn shell_online_ptr(",
            "fn shmem_push(",
            "fn shmem_pop(",
            "struct AtomicVolatileU64",
            "struct ShmemQueue",
            "struct SharedBuffer",
            "struct KbSharedBuffer",
            "fn asm_read_u64(",
            "fn asm_write_u8(",
            "ECHO_SRV_PAYLOAD_START",
            "SHMEM_SRV_PAYLOAD_START",
            "CONSOLE_SRV_PAYLOAD_START",
            "SHELL_PAYLOAD_START",
            "ECHO_SRV_PAYLOAD_END",
            "SHMEM_SRV_PAYLOAD_END",
            "CONSOLE_SRV_PAYLOAD_END",
            "SHELL_PAYLOAD_END",
            "ECHO_SRV_ONLINE",
            "SHMEM_SRV_ONLINE",
            "CON_SRV_ONLINE",
            "SHELL_ONLINE",
            "ECHO_SERVICE_NAME_WORD0",
            "fn echo_payload_start_addr(",
            "fn shmem_payload_start_addr(",
            "fn console_srv_payload_start_addr(",
            "fn shell_payload_start_addr(",
            "font8x16.raw",
        ] {
            assert!(!main.contains(gone), "init/src/main.rs still has `{gone}`");
        }
        // Re-aim (wave-a-c3): the gauntlet itself left too — sender
        // loops, role twins, legs, and the endpoint setup.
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
            "\"[init-tx] sender online",
        ] {
            assert!(!main.contains(gone), "init/src/main.rs still has gauntlet `{gone}`");
        }
        // Re-aim (wave-a-c5): the payload_echo glob left too — the
        // parked multi-process leg + registry twin moved wholesale;
        // init/src/main.rs links nothing from the bootcheck crate, and
        // the reg-doomed probe block is gone with them.
        for banned in [
            "use bootcheck::payload_echo::*;",
            "use bootcheck::payload_common::*;",
            "use bootcheck::payload_console::*;",
            "use bootcheck::payload_shmem::*;",
            "use bootcheck::payload_shell::*;",
            "use bootcheck::payload_registry::*;",
            "mod registry_srv;",
            ".registry_srv.text",
            "fn validate_multi_process(",
            "fn cleanup_multi_process_resources(",
            "fn reg_doomed_client_entry(",
            "fn reg_lookup_call(",
            "REG_DOOMED_TIMED_OUT",
            "REG_DOOMED_TCB_SLOT",
        ] {
            assert!(
                !main.contains(banned),
                "init/src/main.rs kept `{banned}`"
            );
        }
        // Re-aim (wave-a-c4): +1 — `deliver_bootcheck_choreo` arms the
        // choreo doorbell at the end of the provision leg.
        // Re-aim (wave-a-c5): +1 — the probe-delivery comment inside
        // the registry-spawn branch names bootcheck once more.
        assert_eq!(
            main.matches("bootcheck").count(),
            15,
            "init/src/main.rs names bootcheck beyond the wave-a-c5 set"
        );
    }

    /// Re-aim (wave-a-c3): the staging spine's call sites moved with
    /// the gauntlet to bootcheck/src/gauntlet.rs — init kept only the
    /// shared helpers the parked multi-process leg still used.
    /// Re-aim (wave-a-c5): the staging spine moved wholesale — init
    /// carries none of it; the shared helpers and the echo-payload
    /// address users all live in `bootcheck/src/gauntlet.rs` and the
    /// registry twin in `bootcheck/src/payload_registry.rs`.
    #[test]
    fn staging_spine_untouched() {
        let main = read_anchor(INIT_MAIN);
        for needle in [
            "unsafe fn copy_page(",
            "fn init_image_page_count()",
            "fn map_init_image_into_vspace(",
            "fn revoke_init_image_frames(",
            "echo_payload_start_addr()",
            "echo_payload_end_inclusive_addr()",
            "mod registry_srv;",
        ] {
            assert!(
                !main.contains(needle),
                "init/src/main.rs kept staging `{needle}`"
            );
        }
        let gauntlet = read_anchor("bootcheck/src/gauntlet.rs");
        for needle in [
            "fn rodata_start_addr()",
            "fn rodata_end_addr()",
            "fn cleanup_console_and_shell_resources(",
            "const CPTR_CON_TCB: u64 = 1000;",
            "const CPTR_SHELL_TCB: u64 = 2000;",
            "const CON_CODE_MAX_PAGES: usize = 12;",
            "const SHELL_CODE_MAX_PAGES: usize = 10;",
            "echo_payload_start_addr()",
            "echo_payload_end_inclusive_addr()",
            "echo_server_entry_addr()",
            "shmem_payload_start_addr()",
            "shmem_payload_end_inclusive_addr()",
            "shmem_server_entry_addr()",
            "console_srv_payload_start_addr()",
            "console_srv_payload_end_inclusive_addr()",
            "console_server_entry_addr()",
            "shell_payload_start_addr()",
            "shell_payload_end_inclusive_addr()",
            "shell_entry_addr()",
            "shmem_push(",
            "shmem_pop(",
            "asm_write_u32(",
            "KbSharedBuffer",
            "SharedBuffer",
            "ShmemQueue",
        ] {
            assert!(
                gauntlet.contains(needle),
                "bootcheck/src/gauntlet.rs lost staging `{needle}`"
            );
        }
    }

    /// The payload files carry the moved items byte-for-byte: section
    /// attrs, marker strings, entry no-mangle symbols, the font blob
    /// path, and the shared helpers — all exported where init's staging
    /// legs call them.
    #[test]
    fn payload_modules_carry_the_twins() {
        for f in PAYLOAD_FILES {
            let path = repo_root().join(f);
            assert!(path.exists(), "{f} missing");
        }
        let common = read_anchor(PAYLOAD_FILES[0]);
        for needle in [
            "pub struct AtomicVolatileU64(u64);",
            "pub fn load(&self,",
            "pub fn store(&self,",
            "pub unsafe fn asm_read_u64(",
            "pub unsafe fn asm_write_u64(",
            "pub unsafe fn asm_read_u32(",
            "pub unsafe fn asm_write_u32(",
            "pub unsafe fn asm_read_u8(",
            "pub unsafe fn asm_write_u8(",
            "pub struct ShmemQueue {",
            "pub write_idx: AtomicVolatileU64,",
            "pub data: [u64; 128],",
            "pub struct SharedBuffer {",
            "pub p2c: ShmemQueue,",
            "pub struct KbSharedBuffer {",
            "pub width: u32,",
            "pub queue: ShmemQueue,",
        ] {
            assert!(common.contains(needle), "payload_common missing `{needle}`");
        }
        let echo = read_anchor(PAYLOAD_FILES[1]);
        for needle in [
            "#[unsafe(link_section = \".echo_srv.text.start\")]",
            "static ECHO_SRV_PAYLOAD_START: u8 = 0;",
            "#[unsafe(link_section = \".echo_srv.text.end\")]",
            "static ECHO_SRV_PAYLOAD_END: u8 = 0;",
            "*b\"[echo-srv] online\\n\"",
            // Re-aim (wave-a-c3): the in-section memset/memcpy shims
            // dropped — userland_rt exports them and the payload refs
            // resolve through the link now that bootcheck is a real
            // domain, not a feature-gated payload carrier.
            "fn echo_server_main() -> !",
            "extern \"C\" fn echo_server_entry()",
            "fn echo_srv_recv_word(endpoint_cptr: u64, out: *mut RecvOutput)",
            "pub fn echo_payload_start_addr()",
            "pub fn echo_payload_end_inclusive_addr()",
            "pub fn echo_server_entry_addr()",
            // The twin's own protocol constants moved with it, identical.
            "const ECHO_LABEL: u64 = 0xEC_0000;",
            "const ECHO_NEG_LABEL: u64 = 0xEC_0001;",
            "const ECHO_SERVICE_ENDPOINT_SLOT: u64 = 2;",
            "const ECHO_SENDONLY_ENDPOINT_SLOT: u64 = 3;",
            "const ECHO_SERVICE_NEGATIVE_PROBE_CPTR: u64 = CPTR_FAULT_ENDPOINT;",
            "const R01B3_REQ_LABEL: u64 = 0x5230_3142_335F_5251;",
            "const R01B3_RESP_LABEL_BASE: u64 = 0x5230_3142_335F_5300;",
        ] {
            assert!(echo.contains(needle), "payload_echo missing `{needle}`");
        }
        let shmem = read_anchor(PAYLOAD_FILES[2]);
        for needle in [
            "#[unsafe(link_section = \".shmem_srv.text.start\")]",
            "static SHMEM_SRV_PAYLOAD_START: u8 = 0;",
            "#[unsafe(link_section = \".shmem_srv.text.end\")]",
            "static SHMEM_SRV_PAYLOAD_END: u8 = 0;",
            "*b\"[shmem-srv] online\\n\"",
            "fn shmem_server_main() -> !",
            "extern \"C\" fn shmem_server_entry()",
            // Shared queue ops still live inside .shmem_srv.text and are
            // exported for init's keyboard/shmem staging legs.
            "pub fn shmem_push(q_ptr: *mut ShmemQueue, val: u64) -> bool",
            "pub fn shmem_pop(q_ptr: *mut ShmemQueue) -> Option<u64>",
            "pub fn shmem_payload_start_addr()",
            "pub fn shmem_payload_end_inclusive_addr()",
            "pub fn shmem_server_entry_addr()",
        ] {
            assert!(shmem.contains(needle), "payload_shmem missing `{needle}`");
        }
        let console = read_anchor(PAYLOAD_FILES[3]);
        for needle in [
            "#[unsafe(link_section = \".console_srv.text.start\")]",
            "static CONSOLE_SRV_PAYLOAD_START: u8 = 0;",
            "#[unsafe(link_section = \".console_srv.text.end\")]",
            "static CONSOLE_SRV_PAYLOAD_END: u8 = 0;",
            "*b\"[console-srv] TTY online\\n\"",
            "*b\"[console-srv] ERROR: framebuffer retype failed\\n\"",
            "*b\"[console-srv] ERROR: framebuffer map failed\\n\"",
            "include_bytes!(\"../../kernel/src/font8x16.raw\")",
            "fn console_server_main() -> !",
            "extern \"C\" fn console_server_entry()",
            "fn console_draw_glyph(",
            "fn con_srv_online_ptr()",
            "pub fn console_srv_payload_start_addr()",
            "pub fn console_srv_payload_end_inclusive_addr()",
            "pub fn console_server_entry_addr()",
        ] {
            assert!(console.contains(needle), "payload_console missing `{needle}`");
        }
        let shell = read_anchor(PAYLOAD_FILES[4]);
        for needle in [
            "#[unsafe(link_section = \".shell.text.start\")]",
            "static SHELL_PAYLOAD_START: u8 = 0;",
            "#[unsafe(link_section = \".shell.text.end\")]",
            "static SHELL_PAYLOAD_END: u8 = 0;",
            "*b\"[shell] online\\n\"",
            "fn shell_main() -> !",
            "extern \"C\" fn shell_entry()",
            "fn execute_command(",
            "fn shell_online_ptr()",
            "pub fn shell_payload_start_addr()",
            "pub fn shell_payload_end_inclusive_addr()",
            "pub fn shell_entry_addr()",
        ] {
            assert!(shell.contains(needle), "payload_shell missing `{needle}`");
        }
    }

    /// Re-aim (wave-a-c5): the registry twin moved wholesale — it is
    /// `bootcheck/src/payload_registry.rs` now (same `.registry_srv.
    /// text` section, collected by agent.ld for bootcheck.elf), and
    /// init/src/registry_srv.rs is gone.
    #[test]
    fn registry_twin_untouched() {
        let reg = read_anchor("bootcheck/src/payload_registry.rs");
        assert!(
            reg.contains(".registry_srv.text"),
            "registry twin payload missing"
        );
        assert!(
            !repo_root().join("init/src/registry_srv.rs").exists(),
            "init/src/registry_srv.rs survived the wholesale move"
        );
        let gauntlet = read_anchor("bootcheck/src/gauntlet.rs");
        for needle in [
            "registry_payload_start_addr()",
            "registry_server_entry_addr()",
        ] {
            assert!(
                gauntlet.contains(needle),
                "bootcheck lost the registry staging `{needle}`"
            );
        }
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

    /// The lane's own bookkeeping: doc, sidecar, ledger END row,
    /// lib.rs END decl, successor_admits MODS/ROWS.
    #[test]
    fn bookkeeping_and_ledger() {
        let doc = read_anchor(DOC);
        for needle in [
            "wave-a-c2",
            "payload_echo",
            "payload_shmem",
            "payload_console",
            "payload_shell",
            "payload_common",
            "bootcheck",
            "byte-identical",
            "4514",
        ] {
            assert!(doc.contains(needle), "WAVE-A-C2.md missing `{needle}`");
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
        assert!(
            last.contains("| wave-a-c2 |") || successor_admits(last),
            "ledger END row is not wave-a-c2"
        );
        let lib = read_anchor(LIB_RS);
        let last_mod = lib
            .lines()
            .filter(|l| l.starts_with("pub mod "))
            .last()
            .expect("no mod decls");
        assert!(
            last_mod.trim() == "pub mod r_wave_a_c2;"
                || successor_admits(last_mod.trim()),
            "lib.rs END decl is not r_wave_a_c2"
        );
        assert!(
            successor_admits("pub mod r_wave_a_c2;"),
            "MODS missing self"
        );
        assert!(successor_admits("| wave-a-c2 |"), "ROWS missing self");
    }

    /// The lane's re-aim census — every marker the lane planted in
    /// pre-existing pins, per file, exact.
    #[test]
    fn reaim_census() {
        let expected: &[(&str, usize)] = &[
            ("kernel/tests/r01a-host/src/lib.rs", 4),
            ("kernel/tests/r01a-host/src/r28_7.rs", 1),
            ("kernel/tests/r01a-host/src/r_wave_a_c1.rs", 1),
            ("kernel/tests/r01a-host/src/r_class_audit1.rs", 1),
            ("kernel/tests/r01a-host/src/r_class_audit2.rs", 1),
            ("kernel/tests/r01a-host/src/r_audit_door1.rs", 1),
        ];
        for (path, n) in expected {
            let text = read_anchor(path);
            assert_eq!(
                text.matches("Re-aim (wave-a-c2)").count(),
                *n,
                "{path} Re-aim (wave-a-c2) count drifted"
            );
        }
    }
}
