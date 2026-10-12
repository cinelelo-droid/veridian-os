//! U43 integration pins. Behavioral tests of the actual provider,
//! reader, validator and staging are tools/check-u43-host.py.

#[path = "../../../../shared/src/pm_pack.rs"]
mod pm_pack;

#[cfg(test)]
mod tests {
    use crate::source_pins::read_anchor;
    use crate::{d3_contract as d3, spawn_contract as sc};

    #[test]
    fn wire_versions_preserve_prior_clients() {
        assert_eq!(sc::spawn_negotiate_version(1, 4), Some(4));
        assert_eq!(sc::spawn_negotiate_version(1, 3), Some(3));
        assert_eq!(sc::spawn_negotiate_version(1, 2), Some(2));
        assert_eq!(
            sc::SPAWN_REQUEST_OPS_V1,
            [0x70, 0x71, 0x72, 0x73, 0x74, 0x75]
        );
        assert_eq!(sc::SPAWN_REQUEST_OPS_V3, [0x7B, 0x7C]);
        assert_eq!(sc::SPAWN_REQUEST_OPS_V4, [0x7D, 0x7E]);
        assert_eq!(d3::D3_VFS_EXEC_OPEN, 0x4C);
        assert_eq!(d3::D3_VFS_EXEC_READ, 0x4D);
    }

    #[test]
    fn tagged_payload_cannot_alias_control_or_lapse() {
        for value in [0, 0x35, 0x37, 0xFFFF_FFFF, 0x8000_0000] {
            let reply = d3::d3_vfs_val(d3::D3_OP_CHUNK, value);
            assert_ne!(reply, d3::D3_OP_DONE);
            assert!(!d3::d3_vfs_err_reply(reply));
            assert!(!crate::syscall_abi::is_lapse_word(reply));
            assert_eq!(reply >> 32, value);
        }
    }

    #[test]
    fn native_lookup_slot_is_inside_the_surveyed_pm_gap() {
        let adapter = read_anchor("pm/src/tmpfs_native.rs");
        assert!(adapter.contains("const TMPFS_DOOR_SLOT: u64 = 945;"));
        assert!(adapter.contains("cnode_move(cap, 0, TMPFS_DOOR_SLOT)"));
        assert!(adapter.contains("cnode_revoke(TMPFS_DOOR_SLOT)"));
        assert!(
            super::pm_pack::PM_PACK_FRAME_BASE + super::pm_pack::PM_PACK_MAX_FRAMES as u64 <= 945
        );
        assert!(crate::spawn_pool::SPAWN_DOOR_PROBE_TCB_SLOT < 945);
        assert!(945 < crate::spawn_pool::SPAWN_DOOR_EP_SLOT);
        assert!(945 < crate::spawn_pool::SPAWN_POOL_BASE);
    }

    #[test]
    fn private_snapshot_precedes_the_existing_native_loader() {
        let src = read_anchor("pm/src/spawn_door.rs");
        let body =
            &src[src.find("fn spawn_tmpfs_named(").unwrap()..src.find("fn op_run_tmp(").unwrap()];
        let read = body.find("tmpfs_exec::read").unwrap();
        let validate = body.find("elf_image::validate").unwrap();
        let spawn = body.find("spawn_program(").unwrap();
        assert!(read < validate && validate < spawn);
        assert!(body.contains("image.fill(0)"));
        assert!(src.contains(
            "op_tmpfs_request(&out, &mut stage, &mut pool, epoch_ver, sender, bound_name)"
        ));
    }

    #[test]
    fn one_ledger_row_and_amendment_back_the_implementation() {
        let ledger = read_anchor("TRACK-U-NATIVE-USERLAND.md");
        assert_eq!(
            ledger.lines().filter(|l| l.starts_with("| U43 |")).count(),
            1
        );
        let adr = read_anchor("docs/ring0/decisions/ADR-0015-TMPFS-NATIVE-EXEC.md");
        assert!(adr.contains("section 13 additive wire"));
        let manifest = read_anchor("conformance/abi-freeze-1.0.manifest.txt");
        assert!(manifest.contains("D3_VFS_EXEC_READ"));
        assert!(manifest.contains("SPAWN_OP_RUN_TMPV"));
    }
}
