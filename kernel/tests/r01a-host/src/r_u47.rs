//! U47 integration pins; behavioral guarantees use the production-body harness.
#[cfg(test)]
mod tests {
    use crate::d3_contract as d3;
    use crate::source_pins::read_anchor;

    #[test]
    fn named_operations_are_additive_without_raw_wire_changes() {
        assert_eq!(
            [d3::D3_VFS_OPEN, d3::D3_VFS_CREATE_NEW, d3::D3_VFS_WRITE],
            [0x41, 0x50, 0x48]
        );
        assert_eq!(
            [d3::D3_VFS_OPEN_NAMED, d3::D3_VFS_CREATE_NEW_NAMED],
            [0x54, 0x55]
        );
        for path in ["tmpfs/src/main.rs", "vfs_server/src/main.rs"] {
            let body = read_anchor(path);
            assert!(body.contains("D3_VFS_OPEN | D3_VFS_OPEN_NAMED =>"));
            assert!(body.contains("D3_VFS_OPEN_NAMED if out[2] < 5"));
            assert!(body.contains("D3_VFS_CREATE_NEW_NAMED if out[2] < 5"));
            assert!(body.contains("else { d3_wire_name_ok(&name) }"));
        }
    }

    #[test]
    fn block_creation_remains_read_only_and_writer_shares_guard() {
        assert!(
            read_anchor("vfs_server/src/main.rs")
                .contains("D3_VFS_CREATE_NEW_NAMED => d3_vfs_err(D3_VFS_ERR_READ_ONLY)")
        );
        let sdk = read_anchor("userland_rt/src/services.rs");
        assert!(sdk.contains("permit(\"tmpfs\").map_err(crate::writer::Failure::before_create)?"));
        assert!(read_anchor("userland_rt/src/streams.rs").contains("fs::D3_VFS_OPEN_NAMED"));
        let writer = read_anchor("userland_rt/src/writer.rs");
        assert!(writer.contains("Creation::Possible"));
        assert!(writer.contains("pub acknowledged: u64"));
        assert!(writer.contains("pub cleanup_complete: bool"));
        assert!(!writer.contains("fs::D3_VFS_DELETE"));
    }

    #[test]
    fn native_program_uses_args_console_and_ordinary_composition() {
        let program = read_anchor("user/genfile/src/main.rs");
        for needle in [
            "corroborate_ddenv_zero(rdi)",
            "ddenv_args(rdi)",
            "exit(run(args))",
            "services::create_file_with",
            "services::write_stdout",
        ] {
            assert!(program.contains(needle));
        }
        assert!(!program.contains("debug_print"));
        assert!(read_anchor("Cargo.toml").contains("\"user/genfile\""));
        assert!(read_anchor("manifest/userland.toml").contains("elf = \"user-genfile.elf\""));
        assert!(read_anchor("tools/manifest.py").contains("\"genfile\": \"program\""));
    }

    #[test]
    fn observer_uses_new_program_first_and_exact_native_status() {
        let runner = read_anchor("tools/run-u47-tcg.py");
        assert!(
            runner.find("run genfile tmp:7 53").unwrap() < runner.find("run stat tmp:7").unwrap()
        );
        assert!(runner.contains(r"wait pid=\d+ exited code={code}\b"));
        assert!(runner.contains("app[\"demand\"] > app[\"reserve\"]"));
        assert!(runner.contains("bytes(range(53))"));
    }

    #[test]
    fn formal_record_and_single_end_row_back_the_new_contract() {
        let ledger = read_anchor("TRACK-U-NATIVE-USERLAND.md");
        assert_eq!(
            ledger.lines().filter(|l| l.starts_with("| U47 |")).count(),
            1
        );
        assert!(
            ledger
                .lines()
                .skip_while(|l| !l.starts_with("| U47 |"))
                .skip(1)
                .all(|l| l.trim().is_empty() || crate::successor_admits(l.trim()))
        );
        assert!(
            read_anchor("docs/ring0/decisions/ADR-0019-NATIVE-FILE-CREATION.md")
                .contains("section 13 additive wire amendment")
        );
        let manifest = read_anchor("conformance/abi-freeze-1.0.manifest.txt");
        for op in ["D3_VFS_OPEN_NAMED", "D3_VFS_CREATE_NEW_NAMED"] {
            assert!(manifest.contains(op));
        }
        let sidecar = read_anchor("kernel/logs/solo-integration/u47.cmd.txt");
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
