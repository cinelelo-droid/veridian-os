//! U51 wiring witnesses; actual dispatcher/cursor tests: check-u51-host.py.
#[cfg(test)]
mod tests {
    use crate::source_pins::read_anchor;

    #[test]
    fn tagged_block_verbs_have_their_additive_amendment() {
        let contract = read_anchor("shared/src/d3_contract.rs");
        assert!(contract.contains("pub const D3_OP_LOAD_RANGE_TAGGED: u64 = 0x57;"));
        assert!(contract.contains("pub const D3_OP_NEXT_RANGE_TAGGED: u64 = 0x58;"));
        let adr = read_anchor("docs/ring0/decisions/ADR-0021-TAGGED-BLOCK-READS.md");
        for token in [
            "D3_OP_LOAD_RANGE_TAGGED",
            "D3_OP_NEXT_RANGE_TAGGED",
            "PULL_TIMEOUT_US=0",
            "Legacy LOAD_RANGE/NEXT",
        ] {
            assert!(adr.contains(token), "{token}");
        }
        assert!(read_anchor("docs/ring0/ABI-FREEZE-1.0.md").contains("| U51 tagged block reads |"));
    }

    #[test]
    fn native_boot_places_the_device_at_the_existing_declared_bdf() {
        for path in ["tools/run-u41-tcg.py", "tools/run-userland-tcg.sh"] {
            assert!(read_anchor(path).contains("virtio-blk-pci,drive=testdrv,bus=pcie.0,addr=0x3,disable-legacy=on,iommu_platform=on"));
        }
        let loader = read_anchor("init/src/loader.rs");
        let spec = loader
            .split("elf_name: \"virtio_blk_driver.elf\"")
            .nth(1)
            .unwrap()
            .split("// e1000_claim_stub")
            .next()
            .unwrap();
        let flat = spec.split_whitespace().collect::<String>();
        for token in [
            "record_id:0x1800",
            "base_slot:63",
            "claim_span:SlotSpan{base:63,limit:71,}",
            "child_i2d_slot:71",
            "child_d2i_slot:72",
        ] {
            assert!(flat.contains(token), "{token}");
        }
        assert!(loader.contains("inventory.resolve("));
        assert!(loader.contains("claim_span::check_window("));
    }

    #[test]
    fn new_block_operations_follow_the_existing_opener_and_probe_gate() {
        let driver = read_anchor("crates/virtio-blk-driver/src/main.rs");
        let body = driver
            .split("// ── Phase B: the registered door")
            .nth(1)
            .unwrap();
        let no_hello = body.find("_ if !session_open").unwrap();
        let guard = body
            .find("if out[0] != session_tid && out[0] != blk_probe_tid()")
            .unwrap();
        let dispatch = body.find("d3::D3_OP_LOAD_RANGE_TAGGED =>").unwrap();
        assert!(no_hello < guard && guard < dispatch);
        let gated = &body[no_hello..guard];
        assert!(gated.contains("d3::D3_OP_LOAD_RANGE_TAGGED"));
        assert!(gated.contains("d3::D3_OP_NEXT_RANGE_TAGGED"));
        assert!(body.contains("before_op(w0)"));
        assert!(body.contains("after_reply(reply)"));
        assert!(body.contains("if out[2] < 3"));
    }

    #[test]
    fn vfs_uses_the_actual_tagged_consumer_with_existing_named_bounds() {
        let vfs = read_anchor("vfs_server/src/main.rs");
        let body = vfs
            .split("fn domain_read_range(")
            .nth(1)
            .unwrap()
            .split("fn domain_write_range(")
            .next()
            .unwrap();
        for token in [
            "block_read::read_range",
            "PROVIDER_RETRIES",
            "PULL_TIMEOUT_US",
            "call_words_deadline",
            "call_words",
        ] {
            assert!(body.contains(token), "{token}");
        }
        let consumer = read_anchor("vfs_server/src/block_read.rs");
        assert!(consumer.contains("d3::D3_OP_LOAD_RANGE_TAGGED"));
        assert!(consumer.contains("d3::D3_OP_NEXT_RANGE_TAGGED"));
        assert!(!consumer.contains("d3::D3_OP_LOAD_RANGE,"));
        let provider = read_anchor("crates/virtio-blk-driver/src/block_read.rs");
        assert!(provider.contains("use veridian_vfs_proto::tagged_pull::TaggedPull;"));
    }

    #[test]
    fn native_runner_requires_crc_explicit_execution_and_read_only_refusal() {
        let runner = read_anchor("tools/run-u51-tcg.py");
        for token in [
            "[VBLK] VBLK_IRQ_DRIVEN",
            "[VFS] serving",
            "cksum",
            "cp blk:binary.bin tmp:bits",
            "install blk:runtime.elf tmp:app",
            "run tmp:app 7",
            "exec=no name=tmp:plain",
            "removal=not-removed",
            "destination=not-created",
            "wait -t 60s",
            "exited code={code}",
        ] {
            assert!(runner.contains(token), "{token}");
        }
    }

    #[test]
    fn only_tmpfs_commit_extends_confirmation_and_keeps_the_original_outer_deadline() {
        let codec = read_anchor("shell/src/program_launch.rs");
        assert!(codec.contains("pub const TMPFS_COMMIT_US: u64 = 35_000_000;"));
        assert!(codec.contains("if commits && tmpfs"));
        assert!(codec.contains("now.checked_add(TMPFS_COMMIT_US)"));
        assert!(codec.contains("outer_end.map_or(commit_end, |limit| limit.min(commit_end))"));
        assert!(codec.contains("remaining.min(CALL_US)"));
        let extent = codec.find("let remaining = end").unwrap();
        let longer = codec.find("if commits && tmpfs").unwrap();
        let possible = codec.find("effect = Effect::Possible").unwrap();
        assert!(extent < longer && longer < possible);
        assert_eq!(codec.matches("transport.call(").count(), 1);
    }

    #[test]
    fn a_single_end_record_links_the_implementation_and_evidence() {
        let ledger = read_anchor("TRACK-U-NATIVE-USERLAND.md");
        assert_eq!(
            ledger.lines().filter(|l| l.starts_with("| U51 |")).count(),
            1
        );
        assert!(
            ledger
                .lines()
                .skip_while(|l| !l.starts_with("| U51 |"))
                .skip(1)
                .all(|l| l.trim().is_empty() || crate::successor_admits(l.trim()))
        );
        let sidecar = read_anchor("kernel/logs/solo-integration/u51.cmd.txt");
        for field in [
            "TIMESTAMP:",
            "RUNNER:",
            "BASE:",
            "BRANCH:",
            "COMMITS:",
            "SCOPE:",
            "GATES:",
            "never_touched:",
        ] {
            assert!(sidecar.contains(field), "{field}");
        }
    }
}
