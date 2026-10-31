//! `r_wave_a_c5` — lane `feat/wave-a-c5` (wave-a-c5): Wave A step 5 of
//! the init-slim map (`docs/plans/WAVE-A-INIT-SLIM-MAP.md` §6 step 5).
//! A-c5 moves the last evidence-bearing legs out of `init/src` —
//! the inline reg-doomed probe block in `_start` (with
//! `reg_doomed_client_entry`/`reg_lookup_call`/`REG_DOOMED_TIMED_OUT`/
//! `REG_DOOMED_TCB_SLOT`), the parked multi-process arm
//! (`validate_multi_process` + `cleanup_multi_process_resources` and
//! the `copy_page`/`init_image_page_count`/`map_init_image_into_vspace`/
//! `revoke_init_image_frames` spine it shared), and the whole
//! `init/src/registry_srv.rs` twin (verbatim into
//! `bootcheck/src/payload_registry.rs`, `.registry_srv.text` collected
//! by agent.ld for bootcheck.elf). The `experimental-multiprocess`
//! feature flag is decided: folded into bootcheck default-on — the
//! leg runs unconditionally at its Phase-6 position (the flag was
//! already default-on in init; gating it off would silently drop
//! default-on evidence). init's `provision_bootcheck_authority` mint
//! list gains the registry endpoint (`CPTR_REGISTRY_ENDPOINT` ->
//! `BOOTCHECK_REGISTRY_ENDPOINT_SLOT` 51) and the registry agent TCB
//! (`AGENT_TCB_SLOT` -> `BOOTCHECK_REGISTRY_AGENT_TCB_SLOT` 201) so the
//! probe resolves in bootcheck exactly as it did in init — absent
//! `registry.elf`/`bootcheck.elf` the mints no-op and the probe
//! degrades to the same SKIP markers. `shared/src/slot_layout.rs`
//! gains three `BOOTCHECK_*` literal-equal aliases (51/201/141) —
//! §13 amendment row + manifest rebake cover the surface.
//! Marker strings are byte-identical.
//! `| wave-a-c5 |` is the `## U-ledger` END row and
//! `kernel/logs/solo-integration/wave-a-c5.cmd.txt` holds the
//! verbatim gate tails.

#[cfg(test)]
mod tests {
    use crate::source_pins::{read_anchor, repo_root};
    use crate::successor_admits;

    const INIT_MAIN: &str = "init/src/main.rs";
    const GAUNTLET: &str = "bootcheck/src/gauntlet.rs";
    const PAYLOAD_REG: &str = "bootcheck/src/payload_registry.rs";
    const BOOTCHECK_MAIN: &str = "bootcheck/src/main.rs";
    const BOOTCHECK_RT: &str = "bootcheck/src/runtime.rs";
    const SLOT_LAYOUT: &str = "shared/src/slot_layout.rs";
    const AGENT_LD: &str = "agent.ld";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const DOC: &str = "docs/tracku/WAVE-A-C5.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/wave-a-c5.cmd.txt";
    const ABI_MD: &str = "docs/ring0/ABI-FREEZE-1.0.md";
    const MANIFEST: &str = "conformance/abi-freeze-1.0.manifest.txt";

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

    /// init/src/main.rs carries none of the moved items: no parked
    /// multi-process block, no doomed probe, no registry twin, no
    /// bootcheck-crate edge, no AtomicBool leg state.
    #[test]
    fn init_main_dropped_the_probes() {
        let main = read_anchor(INIT_MAIN);
        for gone in [
            "mod registry_srv;",
            "fn validate_multi_process(",
            "fn cleanup_multi_process_resources(",
            "fn reg_doomed_client_entry(",
            "fn reg_lookup_call(",
            "REG_DOOMED_TIMED_OUT",
            "REG_DOOMED_TCB_SLOT",
            "unsafe fn copy_page(",
            "fn init_image_page_count()",
            "fn map_init_image_into_vspace(",
            "fn revoke_init_image_frames(",
            "INIT_IMAGE_BASE",
            "PAGER_TEMP_VADDR",
            "use bootcheck::",
            "AtomicBool",
            "ServiceName",
            "ENABLE_EXPERIMENTAL_MULTI_PROCESS_TEST",
        ] {
            assert!(!main.contains(gone), "init/src/main.rs kept `{gone}`");
        }
        // The doomed probe's inline block in _start is gone — only
        // `A-c5:` provenance comments may still name it.
        assert!(
            !main.contains("REG_DOOMED"),
            "init/src/main.rs kept doomed-probe code"
        );
    }

    /// The probe + parked leg + registry twin landed in bootcheck
    /// verbatim: the gauntlet carries the fns, the byte-identical
    /// markers, and the local consts; the twin is a payload module.
    #[test]
    fn probes_in_bootcheck_verbatim() {
        let g = read_anchor(GAUNTLET);
        for needle in [
            "const REG_DOOMED_TCB_SLOT: u64 = 141;",
            "REG_DOOMED_TIMED_OUT",
            "fn reg_doomed_client_entry(",
            "fn reg_lookup_call(",
            "fn validate_registry_reply_failure()",
            "fn validate_multi_process(",
            "fn cleanup_multi_process_resources(",
            "unsafe fn copy_page(",
            "fn init_image_page_count()",
            "fn map_init_image_into_vspace(",
            "fn revoke_init_image_frames(",
            "const INIT_IMAGE_BASE: u64 = 0x400000;",
        ] {
            assert!(g.contains(needle), "gauntlet missing `{needle}`");
        }
        // Marker parity — byte-identical strings the host pins + TCG
        // chains grep for.
        for marker in [
            "[REG] reply-failure tolerated: SKIP (registry unreachable)",
            "SKIP (doomed spawn failed)",
            "SKIP (priority control failed)",
            "[reg-doomed] call timed out in reply-wait",
            "[reg-doomed] call returned before the deadline",
        ] {
            assert!(g.contains(marker), "gauntlet lost marker `{marker}`");
        }
        // The PASS/FAIL arms still ride the leg's fail! path.
        assert!(
            g.contains("FAIL") && g.contains("PASS"),
            "the probe's PASS/FAIL verdict markers are gone"
        );
        // The multi-process leg runs unconditionally at its Phase-6
        // position — the flag folded default-on.
        assert!(
            g.contains("if !validate_multi_process()"),
            "the multi-process arm is not unconditional"
        );
        let reg = read_anchor(PAYLOAD_REG);
        for needle in [
            ".registry_srv.text",
            "fn registry_server_entry(",
            "pub fn registry_payload_start_addr(",
            "pub fn registry_server_entry_addr(",
            "REGISTRY_SRV_PAYLOAD_START",
            "REGISTRY_SRV_PAYLOAD_END",
        ] {
            assert!(reg.contains(needle), "payload_registry missing `{needle}`");
        }
        // Verbatim move — the twin's line census is the audit's 384.
        assert_eq!(
            reg.lines().count(),
            384,
            "payload_registry.rs is not the verbatim registry_srv copy"
        );
        assert!(
            !repo_root().join("init/src/registry_srv.rs").exists(),
            "init/src/registry_srv.rs survived the wholesale move"
        );
    }

    /// The doomed-probe dispatch: `rust_entry` runs the reply-failure
    /// probe outside the cfg-split sender selection (after the role
    /// twins, before `run_gauntlet`) so r01c2-runtime builds keep it.
    #[test]
    fn probe_dispatch_position() {
        let m = read_anchor(BOOTCHECK_MAIN);
        assert_in_order(
            &m,
            &[
                "spawn_role_twins();",
                "gauntlet::validate_registry_reply_failure()",
                "run_gauntlet(",
            ],
        );
    }

    /// init provisions the two new authorities into bootcheck's root:
    /// the registry endpoint cptr (51) and the registry agent TCB
    /// (201) ride the provision leg's mint list.
    #[test]
    fn init_provisions_probe_authority() {
        let main = read_anchor(INIT_MAIN);
        for needle in [
            "BOOTCHECK_REGISTRY_ENDPOINT_SLOT",
            "BOOTCHECK_REGISTRY_AGENT_TCB_SLOT",
            "crate::runtime::CPTR_REGISTRY_ENDPOINT",
            "crate::loader::AGENT_TCB_SLOT",
        ] {
            assert!(
                main.contains(needle),
                "provision leg missing `{needle}`"
            );
        }
        let sl = read_anchor(SLOT_LAYOUT);
        for needle in [
            "BOOTCHECK_REGISTRY_ENDPOINT_SLOT: u64 = 51",
            "BOOTCHECK_REGISTRY_AGENT_TCB_SLOT: u64 = 201",
            "BOOTCHECK_REG_DOOMED_TCB_SLOT: u64 = 141",
        ] {
            assert!(sl.contains(needle), "slot_layout missing `{needle}`");
        }
    }

    /// The feature-flag fold: no `experimental-multiprocess` decl or
    /// `ENABLE_EXPERIMENTAL_MULTI_PROCESS_TEST` const anywhere; init's
    /// Cargo.toml drops both the feature and the bootcheck dep edge.
    #[test]
    fn feature_flag_folded() {
        let init_cargo = read_anchor("init/Cargo.toml");
        for gone in ["experimental-multiprocess", "bootcheck"] {
            assert!(
                !init_cargo.contains(gone),
                "init/Cargo.toml kept `{gone}`"
            );
        }
        let bc_cargo = read_anchor("bootcheck/Cargo.toml");
        assert!(
            !bc_cargo.contains("experimental-multiprocess"),
            "bootcheck/Cargo.toml kept the feature decl"
        );
        let bc_rt = read_anchor(BOOTCHECK_RT);
        assert!(
            !bc_rt.contains("ENABLE_EXPERIMENTAL_MULTI_PROCESS_TEST"),
            "bootcheck runtime kept the enable const"
        );
        // Runner surfaces: the flag's plumbing is gone (the
        // wave-a-c5 provenance comment may still name it).
        let kvm = read_anchor("tools/run-qemu-linux-kvm.sh");
        for gone in ["--disable-multiprocess", "--enable-multiprocess", "experimental_multiprocess"] {
            assert!(!kvm.contains(gone), "run-qemu-linux-kvm kept `{gone}`");
        }
        let ps1 = read_anchor("tools/create-disk.ps1");
        for gone in ["$DisableMultiProcess", "$EnableMultiProcess", "experimental_multiprocess"] {
            assert!(!ps1.contains(gone), "create-disk.ps1 kept `{gone}`");
        }
    }

    /// The registry twin's section moved linkers: agent.ld collects
    /// `.registry_srv.text` for bootcheck.elf; init/linker.ld collects
    /// no payload sections at all.
    #[test]
    fn linker_sections_moved() {
        let agent = read_anchor(AGENT_LD);
        assert!(
            agent.contains(".registry_srv.text"),
            "agent.ld missing the registry_srv collector"
        );
        let init_ld = read_anchor("init/linker.ld");
        for gone in [
            ".echo_srv.text",
            ".shmem_srv.text",
            ".console_srv.text",
            ".shell.text",
            ".registry_srv.text",
        ] {
            assert!(
                !init_ld.contains(gone),
                "init/linker.ld kept payload section `{gone}`"
            );
        }
    }

    /// Runner staging: the bespoke member loops stage `bootcheck.elf`
    /// alongside `shell` so the moved legs still run under TCG.
    #[test]
    fn runners_stage_bootcheck() {
        for runner in [
            "tools/run-u13-tcg.sh",
            "tools/run-u30-tcg.sh",
            "tools/run-u40-tcg.sh",
            "tools/run-u4-shell-tcg.sh",
        ] {
            let r = read_anchor(runner);
            assert!(
                r.contains("shell bootcheck pm; do"), // Re-aim (pm-domain): pm.elf stages in every member loop
                "{runner} member loop does not stage bootcheck"
            );
        }
        let smoke = read_anchor("tools/check-boot-smoke.sh");
        assert!(smoke.contains("python3 tools/manifest.py members"));
        assert!(smoke.contains("tar_entries+=(\"$elf_base\")"));
        assert!(read_anchor("manifest/userland.toml").contains("elf = \"bootcheck.elf\""));
        // u22's loop carries `fetch` between shell and bootcheck.
        let u22 = read_anchor("tools/run-u22-tcg.sh");
        // Re-aim (pm-domain): pm.elf stages in the member loop.
        assert!(
            u22.contains("bootcheck pm; do"),
            "run-u22 member loop does not stage bootcheck"
        );
        // u3 + g3-assist stage it inside the with_registry arm.
        for runner in ["tools/run-u3-console-tcg.sh", "tools/run-g3-assist-tcg.sh"] {
            let r = read_anchor(runner);
            assert!(
                r.contains("bootcheck.elf"),
                "{runner} does not stage bootcheck.elf"
            );
        }
    }

    /// §13 amendment row + manifest rebake cover the three new
    /// BOOTCHECK_* slot consts.
    #[test]
    fn abi_amendment_and_manifest() {
        let abi = read_anchor(ABI_MD);
        assert!(
            abi.contains("wave-a-c5 (Track U Wave A step 5) | feat/wave-a-c5 |"),
            "ABI-FREEZE-1.0 §13 missing the wave-a-c5 row"
        );
        let man = read_anchor(MANIFEST);
        for needle in [
            "BOOTCHECK_REGISTRY_ENDPOINT_SLOT: u64 = 51",
            "BOOTCHECK_REGISTRY_AGENT_TCB_SLOT: u64 = 201",
            "BOOTCHECK_REG_DOOMED_TCB_SLOT: u64 = 141",
            "wave-a-c5 (Track U Wave A step 5)",
        ] {
            assert!(man.contains(needle), "manifest missing `{needle}`");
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
            "wave-a-c5",
            "reg-doomed",
            "validate_multi_process",
            "registry_srv",
            "payload_registry",
            "experimental-multiprocess",
            "folded",
            "byte-identical",
        ] {
            assert!(doc.contains(needle), "WAVE-A-C5.md missing `{needle}`");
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
            last.contains("| wave-a-c5 |") || successor_admits(last),
            "ledger END row is not wave-a-c5"
        );
        let lib = read_anchor(LIB_RS);
        let last_mod = lib
            .lines()
            .filter(|l| l.starts_with("pub mod "))
            .last()
            .expect("no mod decls");
        assert!(
            last_mod.trim() == "pub mod r_wave_a_c5;"
                || successor_admits(last_mod.trim()),
            "lib.rs END decl is not r_wave_a_c5"
        );
        assert!(
            successor_admits("pub mod r_wave_a_c5;"),
            "MODS missing self"
        );
        assert!(successor_admits("| wave-a-c5 |"), "ROWS missing self");
    }

    /// The lane's re-aim census — every marker the lane planted in
    /// pre-existing pins, per file, exact.
    #[test]
    fn reaim_census() {
        let expected: &[(&str, usize)] = &[
            ("kernel/tests/r01a-host/src/lib.rs", 4),
            ("kernel/tests/r01a-host/src/r27_8.rs", 1),
            ("kernel/tests/r01a-host/src/r_audit_merge4.rs", 1),
            ("kernel/tests/r01a-host/src/r_class3_r3_rev1.rs", 1),
            ("kernel/tests/r01a-host/src/r_mm_audit1.rs", 1),
            ("kernel/tests/r01a-host/src/r28_1.rs", 1),
            ("kernel/tests/r01a-host/src/r_audit_door1.rs", 2),
            ("kernel/tests/r01a-host/src/r_class_audit2.rs", 1),
            ("kernel/tests/r01a-host/src/r_door1_corr.rs", 1),
            ("kernel/tests/r01a-host/src/r_u22.rs", 2),
            ("kernel/tests/r01a-host/src/r_u24.rs", 1),
            ("kernel/tests/r01a-host/src/r_urt_r1_corr.rs", 1),
            ("kernel/tests/r01a-host/src/r_urt_rev1.rs", 1),
            ("kernel/tests/r01a-host/src/r_wave_a_c1.rs", 1),
            ("kernel/tests/r01a-host/src/r_wave_a_c2.rs", 5),
            ("kernel/tests/r01a-host/src/r_wave_a_c3.rs", 2),
        ];
        for (path, n) in expected {
            let text = read_anchor(path);
            assert_eq!(
                text.matches("Re-aim (wave-a-c5)").count(),
                *n,
                "{path} Re-aim (wave-a-c5) count drifted"
            );
        }
    }
}
