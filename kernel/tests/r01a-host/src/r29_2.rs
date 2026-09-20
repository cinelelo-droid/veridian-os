//! Phase 29.2 (p29/b-blkconf) — BLK-CONF v1 oracle port: the
//! `conformance/blk` case/link/table/loopback oracle lands on the
//! merged tree, and the Ring-3 client is adapted into
//! `conformance/blk-tcg-client` for the reply-bound domain wire
//! (deadline-armed `SYS_CALL` on the provider door, `D3_OP_NEXT`
//! per-word pull, HELLO depositing `CLIENT_ENDPOINT_SLOT`@99).
//!
//! Binding dispositions this step executes:
//!   * P29-R4 — contract wins over driver behavior: `D3_OP_STORE_CHUNK`
//!     expects the `D3_OP_ACK` reply the contract names (the roadmap
//!     branch's F-28-1 divergence is absent on this tree).
//!   * P29-R9 + DQ-29-2a — the client is a claims-free domain staged as
//!     `vfs_server.elf` under the conf profile (init feature
//!     `blk-conf-profile`, which suppresses the vblk spec's svc
//!     choreography so the door wire stays live on the fresh claim
//!     generation for the whole run).
//!   * DQ-29-3 — `fresh_provider: true` is honest: door_probe no longer
//!     HELLOs (28.8 F-6), so `no-hello` runs live against the merged
//!     provider; the vfs-dependent chains are dropped.

#[cfg(test)]
mod tests {
    use crate::source_pins::read_anchor;

    const CASES: &str = "conformance/blk/src/cases.rs";
    const LOOPBACK: &str = "conformance/blk/src/loopback.rs";
    const LOOPBACK_EXPECTED: &str = "conformance/blk/expected/loopback-host.txt";
    const CLIENT: &str = "conformance/blk-tcg-client/src/main.rs";
    const CLIENT_MANIFEST: &str = "conformance/blk-tcg-client/Cargo.toml";
    const INIT_LOADER: &str = "init/src/loader.rs";
    const INIT_MANIFEST: &str = "init/Cargo.toml";
    const RUNNER: &str = "tools/run-blk-conf-tcg.sh";
    const D3_CONTRACT: &str = "shared/src/d3_contract.rs";

    fn flat(src: &str) -> String {
        src.chars().filter(|c| !c.is_whitespace()).collect()
    }

    /// The ten-case list is the ported oracle verbatim — same names,
    /// same order, `expect_err`/`expect_done` zero-payload contract.
    /// 30.5 (P30-R7): v2's eleven cases append after `device-io`; the
    /// v1 names and order are untouched.
    #[test]
    fn blk_conf_case_list_ported() {
        let cases = read_anchor(CASES);
        for name in [
            "no-hello",
            "hello",
            "load-single-sector",
            "load-max-range",
            "load-zero-count",
            "load-oversized",
            "store-readback",
            "store-chunk-oversized",
            "unknown-op",
            "device-io",
        ] {
            assert!(cases.contains(name), "case {name} must be ported");
        }
        for name in [
            "load-content-pinned",
            "reconnect-re-hello",
            "foreign-tid-hello",
            "adv-next-idle",
            "adv-ops-after-terminal",
            "adv-hello-malformed",
            "adv-interleave-restages",
            "torn-store-partial",
            "torn-store-commit-rejected",
            "torn-store-failed-chunk",
            "device-err-recovery",
        ] {
            assert!(cases.contains(name), "v2 case {name} missing");
        }
        let flat_cases = flat(&cases);
        assert!(
            flat_cases.contains("CASE_COUNT:usize=28"),
            "v3 grows the case list additively to twenty-eight (31.7)"
        );
        // DQ-29-3: the fresh-provider knob exists and the TCG config
        // sets it true (door_probe no longer HELLOs).
        assert!(flat_cases.contains("fresh_provider:bool"));
    }

    /// The host loopback carries the contract's ACK replies: HELLO and
    /// STORE_CHUNK emit `D3_OP_ACK` (P29-R4 — the roadmap branch's
    /// F-28-1 divergence is absent here).
    #[test]
    fn loopback_emits_contract_acks() {
        let flat_lb = flat(&read_anchor(LOOPBACK));
        assert!(
            flat_lb.contains("D3_OP_ACK"),
            "loopback must emit D3_OP_ACK on HELLO + STORE_CHUNK (P29-R4)"
        );
        assert!(
            flat_lb.contains("NoAckOnStoreChunk"),
            "the ACK-drop mutation keeps store-readback honest"
        );
    }

    /// The pinned host table is the v1 ten + v2's eleven + v3's seven
    /// PASS rows + the summary row (30.5/31.7 additive — v1/v2 rows
    /// untouched).
    #[test]
    fn loopback_expected_table_pinned() {
        let expected = read_anchor(LOOPBACK_EXPECTED);
        assert_eq!(expected.matches("\tPASS").count(), 28);
        assert!(expected.contains("summary\tpass=28 fail=0 skip=0"));
    }

    /// The TCG client is adapted to the reply-bound door wire: HELLO
    /// deposits `DOMAIN_SERVICE_CLIENT_ENDPOINT_SLOT` via cap_transfer,
    /// the stream arm pulls each payload word with `D3_OP_NEXT`, and
    /// the provider door is found with `OP_LOOKUP` on
    /// `DOMAIN_SERVICE_REGISTRY_SLOT`.
    #[test]
    fn tcg_client_uses_reply_bound_wire() {
        let flat_client = flat(&read_anchor(CLIENT));
        for needle in [
            "DOMAIN_SERVICE_REGISTRY_SLOT",
            "DOMAIN_SERVICE_CLIENT_ENDPOINT_SLOT",
            "OP_LOOKUP",
            "d3::D3_OP_HELLO",
            "d3::D3_OP_NEXT",
            "d3::D3_OP_ACK",
            "cap_transfer",
            "extra_caps=1",
            "fresh_provider:true",
            "scratch_lba:SCRATCH_LBA",
            "backing_sectors:IMAGE_SECTORS",
        ] {
            assert!(
                flat_client.contains(needle),
                "client must carry {needle}"
            );
        }
    }

    /// The conf profile exists and suppresses the svc choreography on
    /// every service spec (the vblk revoke/continuity cycle would pull
    /// the door mid-run — DQ-29-3).
    #[test]
    fn conf_profile_suppresses_svc_choreo() {
        let manifest = read_anchor(INIT_MANIFEST);
        assert!(
            manifest.contains("blk-conf-profile"),
            "init must declare the blk-conf-profile feature"
        );
        let flat_loader = flat(&read_anchor(INIT_LOADER));
        assert!(
            flat_loader.contains("cfg(feature=\"blk-conf-profile\")"),
            "the suppression point is cfg'd on blk-conf-profile"
        );
        assert!(
            flat_loader.contains("[init-svc]svcchoreosuppressed(blk-confprofile)"),
            "the suppression marker must print"
        );
    }

    /// The TCG runner stages the client ELF as `vfs_server.elf` (rides
    /// the claims-free spec — DQ-29-2a) and pins the native table.
    #[test]
    fn runner_stages_client_and_pins_table() {
        let runner = read_anchor(RUNNER);
        let flat_runner = flat(&runner);
        for needle in [
            "blk-conf-profile",
            "blk-tcg-client/Cargo.toml",
            "vfs_server.elf",
            "native-tcg.txt",
            "blkconf_table=pinned_match",
            "blkconf_verdict=",
        ] {
            assert!(runner.contains(needle), "runner must carry {needle}");
        }
        assert!(
            flat_runner.contains("[BLK-CONF]"),
            "the runner greps the [BLK-CONF] marker stream"
        );
        // The client is a standalone workspace on libveridian +
        // veridian-shared + the no_std blk-conf cases crate.
        let manifest = read_anchor(CLIENT_MANIFEST);
        for needle in ["[workspace]", "blk-conf", "veridian-shared", "libveridian"] {
            assert!(manifest.contains(needle), "client manifest: {needle}");
        }
    }

    /// The contract sidecar pins the ops the oracle relies on — ACK is
    /// what STORE_CHUNK reads back (P29-R4); NEXT is the pull op.
    #[test]
    fn contract_carries_ack_and_next() {
        let flat_contract = flat(&read_anchor(D3_CONTRACT));
        for needle in [
            "D3_OP_ACK:u64=0x36",
            "D3_OP_NEXT:u64=0x38",
            "D3_OP_HELLO:u64=0x30",
        ] {
            assert!(
                flat_contract.contains(needle),
                "contract must carry {needle}"
            );
        }
    }
}
