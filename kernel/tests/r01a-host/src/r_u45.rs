//! U45 integration pins; production-body behavior is exercised by check-u45-host.py.

#[cfg(test)]
mod tests {
    use crate::console_contract as cc;
    use crate::source_pins::read_anchor;

    #[test]
    fn output_is_additive_to_the_original_console_alphabet() {
        assert_eq!(cc::CONSOLE_REQUEST_OPS_V1, [0x60, 0x61, 0x62, 0x63, 0x64]);
        assert_eq!(cc::CONSOLE_REQUEST_OPS_EXT, [0x69]);
        assert_eq!(cc::CONSOLE_OP_OUTPUT, 0x69);
        assert!(cc::console_op_known(cc::CONSOLE_OP_OUTPUT));
        assert_eq!(cc::console_op_name(cc::CONSOLE_OP_OUTPUT), "OUTPUT");
        assert_eq!(cc::CONSOLE_CHUNK_BYTES, 48);
    }

    #[test]
    fn native_programs_are_composed_with_args_and_existing_exit() {
        let manifest = read_anchor("manifest/userland.toml");
        let workspace = read_anchor("Cargo.toml");
        for name in ["cat", "cksum"] {
            assert!(manifest.contains(&format!("elf = \"user-{name}.elf\"")));
            assert!(manifest.contains(&format!("run = \"{name}\"")));
            assert!(workspace.contains(&format!("\"user/{name}\"")));
            let program = read_anchor(&format!("user/{name}/src/main.rs"));
            assert!(program.contains("rdi != DDENV_MAP_VADDR || !corroborate_ddenv_zero(rdi)"));
            assert!(program.contains("ddenv_args(rdi)"));
            assert!(program.contains("args.argc != 2"));
            assert!(program.contains("exit(run(args))"));
            assert!(program.contains("services::read_file(path, sink)"));
            assert!(program.contains("services::write_stdout"));
        }
    }

    #[test]
    fn native_stream_adapter_uses_registry_deadlines_and_process_guard() {
        let adapter = read_anchor("userland_rt/src/services.rs");
        assert!(adapter.contains("DOMAIN_SERVICE_REGISTRY_SLOT"));
        assert!(adapter.contains("reply == 0 && out.extra_caps_count == 1"));
        assert!(adapter.contains("crate::call_words_deadline(endpoint, words, timeout_us)"));
        assert!(adapter.contains("compare_exchange(false, true, Ordering::Acquire"));
        let reader = read_anchor("userland_rt/src/streams.rs");
        for op in ["D3_VFS_FSTAT", "D3_VFS_READ_TAGGED", "D3_VFS_NEXT_TAGGED"] {
            assert!(reader.contains(op));
        }
        assert!(reader.contains("const WINDOW: usize = 512;"));
        assert!(reader.contains("const TOTAL_US: u64 = 60_000_000;"));
        assert!(reader.contains("transport.revoke(ep)"));
    }

    #[test]
    fn emulation_starts_with_new_programs_and_requires_successful_exit() {
        let runner = read_anchor("tools/run-u45-tcg.py");
        assert!(runner.contains("run cat blk:hello.txt"));
        assert!(runner.contains("run cksum blk:binary.bin"));
        assert!(runner.contains(r"wait pid=\d+ exited code=0"));
        assert!(runner.contains("\"frames\": 1 + (tar_bytes + 4095) // 4096"));
        assert!(runner.contains("app[\"demand\"] > app[\"reserve\"]"));
    }

    #[test]
    fn formal_amendment_and_one_end_record_cover_the_implementation() {
        let ledger = read_anchor("TRACK-U-NATIVE-USERLAND.md");
        assert_eq!(
            ledger.lines().filter(|l| l.starts_with("| U45 |")).count(),
            1
        );
        // Re-aim (u46): the U45 END row may acquire admitted successors.
        assert!(
            ledger
                .lines()
                .skip_while(|l| !l.starts_with("| U45 |"))
                .skip(1)
                .all(|l| l.trim().is_empty() || crate::successor_admits(l.trim()))
        );
        let adr = read_anchor("docs/ring0/decisions/ADR-0017-NATIVE-PROGRAM-OUTPUT.md");
        assert!(adr.contains("section 13 additive wire amendment"));
        let manifest = read_anchor("conformance/abi-freeze-1.0.manifest.txt");
        assert!(manifest.contains("CONSOLE_OP_OUTPUT"));
        let sidecar = read_anchor("kernel/logs/solo-integration/u45.cmd.txt");
        for field in [
            "TIMESTAMP:",
            "RUNNER:",
            "BASE:",
            "BRANCH:",
            "COMMITS:",
            "SCOPE:",
        ] {
            assert!(sidecar.contains(field));
        }
    }
}
