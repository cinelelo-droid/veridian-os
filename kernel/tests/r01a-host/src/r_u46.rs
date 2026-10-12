//! U46 integration pins; check-u46-host.py executes production behavior.

#[cfg(test)]
mod tests {
    use crate::d3_contract as d3;
    use crate::source_pins::read_anchor;

    #[test]
    fn metadata_geometry_is_additive_and_old_wires_remain() {
        assert_eq!(
            [d3::D3_VFS_LS, d3::D3_VFS_STAT, d3::D3_VFS_FSTAT],
            [0x44, 0x45, 0x51]
        );
        assert_eq!([d3::D3_VFS_LS_TAGGED, d3::D3_VFS_STAT_TAGGED], [0x52, 0x53]);
        assert_eq!(d3::D3_VFS_METADATA_BYTES, 56);
        assert!(d3::D3_VFS_METADATA_BYTES * d3::D3_VFS_METADATA_MAX <= d3::D3_BULK_MAX);
        let mut name = [0; 32];
        name[0] = b'5';
        assert!(d3::d3_tagged_name_ok(&name));
        assert!(!d3::d3_wire_name_ok(&name));
    }

    #[test]
    fn both_providers_keep_legacy_arms_and_use_existing_tagged_stages() {
        for path in ["tmpfs/src/main.rs", "vfs_server/src/main.rs"] {
            let source = read_anchor(path);
            assert!(source.contains("D3_VFS_LS_TAGGED if out[2] < 1"));
            assert!(source.contains("D3_VFS_STAT_TAGGED if out[2] < 5"));
            assert!(source.contains("tagged[idx].arm(count * D3_VFS_METADATA_BYTES)"));
            assert!(source.contains("D3_VFS_LS =>"));
            assert!(source.contains("D3_VFS_STAT =>"));
        }
    }

    #[test]
    fn native_composition_uses_sdk_args_and_existing_exit() {
        let workspace = read_anchor("Cargo.toml");
        let manifest = read_anchor("manifest/userland.toml");
        for name in ["ls", "stat"] {
            assert!(workspace.contains(&format!("\"user/{name}\"")));
            assert!(manifest.contains(&format!("elf = \"user-{name}.elf\"")));
            let program = read_anchor(&format!("user/{name}/src/main.rs"));
            assert!(program.contains("corroborate_ddenv_zero(rdi)"));
            assert!(program.contains("ddenv_args(rdi)"));
            assert!(program.contains("exit(run(args))"));
            assert!(program.contains("services::write_stdout"));
        }
        let sdk = read_anchor("userland_rt/src/services.rs");
        for op in ["pub fn list_files(", "pub fn stat_file("] {
            let body = sdk.split(op).nth(1).unwrap();
            assert!(body.split('}').next().unwrap().contains("permit(service)?"));
        }
    }

    #[test]
    fn native_observer_starts_with_metadata_and_requires_exit_status() {
        let runner = read_anchor("tools/run-u46-tcg.py");
        assert!(runner.contains("run ls -l blk:"));
        assert!(runner.contains("run stat blk:binary.bin"));
        assert!(runner.contains(r"wait pid=\d+ exited code={code}\b"));
        assert!(runner.contains("app[\"demand\"] > app[\"reserve\"]"));
    }

    #[test]
    fn formal_record_and_one_end_row_back_the_new_wire() {
        let ledger = read_anchor("TRACK-U-NATIVE-USERLAND.md");
        assert_eq!(
            ledger.lines().filter(|l| l.starts_with("| U46 |")).count(),
            1
        );
        assert!(
            ledger
                .lines()
                .skip_while(|l| !l.starts_with("| U46 |"))
                .skip(1)
                .all(|l| l.trim().is_empty() || crate::successor_admits(l.trim()))
        );
        let adr = read_anchor("docs/ring0/decisions/ADR-0018-NATIVE-METADATA-SNAPSHOTS.md");
        assert!(adr.contains("section 13 additive wire amendment"));
        let manifest = read_anchor("conformance/abi-freeze-1.0.manifest.txt");
        assert!(manifest.contains("D3_VFS_LS_TAGGED"));
        assert!(manifest.contains("d3_tagged_name_ok"));
        let sidecar = read_anchor("kernel/logs/solo-integration/u46.cmd.txt");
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
