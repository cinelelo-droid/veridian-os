//! U48 integration pins; check-u48-host.py executes the lifetime behavior.
#[cfg(test)]
mod tests {
    use crate::d3_contract as d3;
    use crate::source_pins::read_anchor;

    #[test]
    fn removal_is_additive_and_preserves_legacy_wires() {
        assert_eq!(d3::D3_VFS_DELETE, 0x49);
        assert_eq!(d3::D3_VFS_DELETE_NAMED, 0x56);
        assert_eq!(d3::D3_VFS_CREATE_NEW_NAMED, 0x55);
        for path in ["tmpfs/src/main.rs", "vfs_server/src/main.rs"] {
            assert!(read_anchor(path).contains("D3_VFS_DELETE_NAMED if out[2] < 5"));
        }
        let ram = read_anchor("tmpfs/src/main.rs");
        assert!(ram.contains("D3_VFS_DELETE | D3_VFS_DELETE_NAMED =>"));
        let body = ram
            .split("D3_VFS_DELETE | D3_VFS_DELETE_NAMED =>")
            .nth(1)
            .unwrap();
        let lease = body.find("file_exec_locked(f)").unwrap();
        let scrub = body.find("arena.release(f)").unwrap();
        let free = body.find("files[f].used = false").unwrap();
        assert!(lease < scrub && scrub < free);
        assert!(body[..lease].contains("else { d3_wire_name_ok(&name) }"));
    }

    #[test]
    fn sdk_shares_guards_and_block_deletion_stays_read_only() {
        let sdk = read_anchor("userland_rt/src/services.rs");
        let body = sdk.split("pub fn remove_file(").nth(1).unwrap();
        assert!(
            body.contains("permit(\"tmpfs\").map_err(crate::removal::Failure::before_remove)?")
        );
        assert!(
            read_anchor("vfs_server/src/main.rs")
                .contains("D3_VFS_DELETE_NAMED => d3_vfs_err(D3_VFS_ERR_READ_ONLY)")
        );
        let codec = read_anchor("userland_rt/src/removal.rs");
        for needle in [
            "pub removal: Removal",
            "pub cleanup_complete: bool",
            "Removal::Possible",
            "Removal::Removed",
        ] {
            assert!(codec.contains(needle));
        }
        assert_eq!(codec.matches("fs::D3_VFS_DELETE_NAMED").count(), 1);
    }

    #[test]
    fn native_rm_uses_args_console_exit_and_manifest() {
        let program = read_anchor("user/rm/src/main.rs");
        for needle in [
            "corroborate_ddenv_zero(rdi)",
            "ddenv_args(rdi)",
            "exit(run(args))",
            "services::remove_file",
            "services::write_stdout",
        ] {
            assert!(program.contains(needle));
        }
        assert!(read_anchor("Cargo.toml").contains("\"user/rm\""));
        assert!(read_anchor("manifest/userland.toml").contains("elf = \"user-rm.elf\""));
        assert!(read_anchor("tools/manifest.py").contains("\"rm\": \"program\""));
    }

    #[test]
    fn observer_starts_with_rm_and_requires_actual_status_and_capacity_fit() {
        let runner = read_anchor("tools/run-u48-tcg.py");
        assert!(
            runner.find("run rm tmp:u48-missing").unwrap()
                < runner.find("run genfile tmp:7 65536").unwrap()
        );
        assert!(runner.contains(r"wait pid=\d+ exited code={code}\b"));
        assert!(runner.contains("app[\"demand\"] > app[\"reserve\"]"));
        assert!(runner.contains("run rm blk:hello.txt"));
    }

    #[test]
    fn formal_record_and_single_end_row_back_the_new_operation() {
        let ledger = read_anchor("TRACK-U-NATIVE-USERLAND.md");
        assert_eq!(
            ledger.lines().filter(|l| l.starts_with("| U48 |")).count(),
            1
        );
        assert!(
            ledger
                .lines()
                .skip_while(|l| !l.starts_with("| U48 |"))
                .skip(1)
                .all(|l| l.trim().is_empty() || crate::successor_admits(l.trim()))
        );
        assert!(
            read_anchor("docs/ring0/decisions/ADR-0020-NATIVE-FILE-REMOVAL.md")
                .contains("section 13 additive wire amendment")
        );
        assert!(
            read_anchor("conformance/abi-freeze-1.0.manifest.txt").contains("D3_VFS_DELETE_NAMED")
        );
        let sidecar = read_anchor("kernel/logs/solo-integration/u48.cmd.txt");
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
