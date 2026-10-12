//! U44 integration pins. Actual dispatch/transport tests live in check-u44-host.py.

#[cfg(test)]
mod tests {
    use crate::d3_contract as d3;
    use crate::source_pins::read_anchor;

    #[test]
    fn additive_binary_ops_preserve_legacy_and_exec_wires() {
        assert_eq!(
            [
                d3::D3_VFS_READ,
                d3::D3_VFS_READ_BULK,
                d3::D3_VFS_ATTR,
                d3::D3_VFS_EXEC_OPEN,
                d3::D3_VFS_EXEC_READ
            ],
            [0x42, 0x4A, 0x4B, 0x4C, 0x4D]
        );
        assert_eq!(
            [
                d3::D3_VFS_READ_TAGGED,
                d3::D3_VFS_NEXT_TAGGED,
                d3::D3_VFS_CREATE_NEW,
                d3::D3_VFS_FSTAT
            ],
            [0x4E, 0x4F, 0x50, 0x51]
        );
        assert_eq!(d3::D3_VFS_ERR_EXISTS, 15);
        assert_eq!(d3::D3_VFS_ERR_BUSY, 14);
    }

    #[test]
    fn both_native_providers_serve_binary_reads_and_clear_epoch_state() {
        for path in ["tmpfs/src/main.rs", "vfs_server/src/main.rs"] {
            let source = read_anchor(path);
            assert!(source.contains("D3_VFS_READ_BULK | D3_VFS_READ_TAGGED =>"));
            assert!(source.contains("D3_VFS_FSTAT if out[2] < 2"));
            assert!(source.contains("D3_VFS_NEXT_TAGGED =>"));
            assert!(source.contains("TAGGED_PULL))[idx].clear()"));
        }
        let ro = read_anchor("vfs_server/src/main.rs");
        assert!(ro.contains("D3_VFS_CREATE | D3_VFS_CREATE_NEW | D3_VFS_WRITE | D3_VFS_DELETE =>"));
    }

    #[test]
    fn install_and_plain_copy_route_to_the_actual_native_adapter() {
        let shell = read_anchor("shell/src/main.rs");
        assert!(shell.contains("\"install\" => cmd_install(con"));
        assert!(shell.contains("cmd_transfer(con, arg, true)"));
        assert!(shell.contains("cmd_transfer(con, arg, false)"));
        assert!(shell.contains("executable && !dname.starts_with(\"tmp:\")"));
        assert!(shell.contains("file_transfer_native::copy(sep, spath, dep, dpath, executable)"));
        let native = read_anchor("shell/src/file_transfer_native.rs");
        assert!(native.contains("call_words_deadline(endpoint, &message, timeout_us)"));
        assert!(native.contains("sched_now_us()"));
    }

    #[test]
    fn binary_fixture_deliberately_exercises_old_wire_sentinels() {
        let runner = read_anchor("tools/run-u44-tcg.py");
        assert!(runner.contains("0x35, 0x37, 2**64 - 1"));
        assert!(runner.contains("cp blk:binary.bin tmp:bits"));
        assert!(runner.contains("install blk:runtime.elf tmp:app"));
        assert!(runner.contains("[BYE] exit code=7"));
    }

    #[test]
    fn ledger_and_formal_amendment_back_the_native_implementation() {
        let ledger = read_anchor("TRACK-U-NATIVE-USERLAND.md");
        assert_eq!(
            ledger.lines().filter(|l| l.starts_with("| U44 |")).count(),
            1
        );
        let adr = read_anchor("docs/ring0/decisions/ADR-0016-NATIVE-BINARY-TRANSFER.md");
        assert!(adr.contains("section 13 additive wire amendment"));
        let manifest = read_anchor("conformance/abi-freeze-1.0.manifest.txt");
        assert!(manifest.contains("D3_VFS_FSTAT"));
        assert!(manifest.contains("D3_VFS_CREATE_NEW"));
    }
}
