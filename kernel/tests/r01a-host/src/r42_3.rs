//! Phase 42.3 (p42/3-release) — release engineering (H): structural pins
//! over `tools/release.sh` (the P42-R5 release set + MANIFEST.sha256 +
//! the `--verify` leg), `docs/ring0/RELEASE-1.0.md` (the artefact list +
//! input pins + the P42-R2 honesty ruling verbatim), the lane's real-run
//! evidence recorded in the sidecar, and the ledger row at END.
//!
//! BOUND (P42-R2): the pins assert the machinery and the recorded
//! evidence — that the script exists, is executable, builds the ratified
//! set, emits an input-pinned sha256 manifest, and carries a verify leg
//! the lane actually ran green. They never assert a cryptographic
//! signature (a named bound) and never assert a K-gated runtime leg.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor};

    const SCRIPT: &str = "tools/release.sh";
    const DOC: &str = "docs/ring0/RELEASE-1.0.md";
    const PLAN: &str = "PLAN-PHASE42.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/r42-3-release.cmd.txt";

    fn script() -> String {
        read_anchor(SCRIPT)
    }

    #[test]
    fn release_script_exists_and_is_executable() {
        let meta = std::fs::metadata(anchor_path(SCRIPT)).expect("tools/release.sh is absent");
        use std::os::unix::fs::PermissionsExt;
        assert!(
            meta.permissions().mode() & 0o111 != 0,
            "tools/release.sh is not executable"
        );
    }

    #[test]
    fn script_builds_the_ratified_set() {
        let s = script();
        for needle in [
            "veridian-bootloader",
            "x86_64-unknown-uefi",
            "veridian-kernel",
            "x86_64-unknown-none",
            "-p init",
            "-p vmm_smoke",
            "vmm_smoke.elf",
            "build_d1_disk.py",
            "tools/linux-guest/build.sh",
            "bzImage",
            "initramfs.cpio",
            "d1.img",
        ] {
            assert!(s.contains(needle), "release.sh missing build leg: {needle}");
        }
    }

    #[test]
    fn script_uses_the_runner_feature_pins() {
        let s = script();
        // The QUICKSTART set's pins verbatim — not a different profile.
        assert!(
            s.contains("r02b-i1-logical-topology,pci-program,iommu-program-confirm"),
            "kernel feature pin drifted"
        );
        assert!(s.contains("blk-conf-profile"), "init feature pin drifted");
    }

    #[test]
    fn script_member_list_is_manifest_derived_never_local() {
        let s = script();
        assert!(
            s.contains("manifest.py members"),
            "release.sh must read the member list from tools/manifest.py"
        );
        // No script-local roster: manifest member elf names must not be
        // hard-coded (vmm_smoke.elf is the vmm leg, not a member).
        for elf in [
            "registry.elf",
            "virtio_blk_driver.elf",
            "vfs_server.elf",
            "tmpfs.elf",
            "console.elf",
            "shell.elf",
            "bootcheck.elf",
            "assistant.elf",
            "user-hello.elf",
            "user-bye.elf",
            "user-filereader.elf",
            "user-fetch.elf",
            "user-ask.elf",
            "user-bench.elf",
            "user-bulkread.elf",
            "user-fsbind.elf",
            "user-fsprobe.elf",
            "user-pmprobe.elf",
        ] {
            assert!(
                !s.contains(elf),
                "release.sh carries a script-local member name: {elf}"
            );
        }
    }

    #[test]
    fn script_stages_the_runner_esp_layout() {
        let s = script();
        for needle in [
            "EFI/BOOT/BOOTX64.EFI",
            "EFI/veridian",
            "kernel.bin",
            "init.elf",
            "initramfs.tar",
            "-O binary",
        ] {
            assert!(s.contains(needle), "ESP layout leg missing: {needle}");
        }
    }

    #[test]
    fn script_emits_manifest_with_input_pins_header() {
        let s = script();
        for needle in [
            "MANIFEST.sha256",
            "sha256sum",
            "source_commit=",
            "rust_toolchain_toml_sha256=",
            "toolchain_channel=",
            "cargo_lock_sha256=",
            "qemu_version=",
            "ovmf_",
            "kernel_features=",
            "init_features=",
            "buildroot=",
            "host=",
        ] {
            assert!(
                s.contains(needle),
                "manifest input-pins header missing: {needle}"
            );
        }
        // Pinned, never shipped: the header must name the input posture.
        assert!(
            s.contains("never shipped"),
            "the pinned-never-shipped note is absent"
        );
    }

    #[test]
    fn script_carries_the_verify_leg() {
        let s = script();
        for needle in ["--verify", "[VERIFY]", "byte-identical"] {
            assert!(s.contains(needle), "verify leg missing: {needle}");
        }
        // Re-aim (w25-release-pipeline): comparison now validates both
        // trees before comparing artifact maps and exact input-pin keys.
        assert!(
            s.contains("\"$release_tool\" compare \"$out_dir\" \"$final_dir\""),
            "verify must compare the reference and completed rebuilt trees"
        );
        let verifier = read_anchor("tools/release_artifacts.py");
        assert!(verifier.contains("check(reference)"));
        assert!(verifier.contains("check(rebuilt)"));
        assert!(verifier.contains("old_records.get(path) != new_records.get(path)"));
        // A clean linux-guest rebuild, not an incremental reuse.
        assert!(
            s.contains("buildroot-*/output"),
            "verify's linux-guest leg must clean-rebuild (output wiped)"
        );
    }

    #[test]
    fn reproducibility_guards_are_in_place() {
        let s = script();
        // BOOTX64.EFI: rust-lld stamps the COFF TimeDateStamp and the
        // CodeView record (stamp + RSDS GUID) with the wall clock —
        // the shipped copy is normalized or --verify drifts.
        // Re-aim (w25-release-pipeline): the bounded normalizer is shared
        // with offline verification; the pinned PE byte recipe is retained.
        assert!(s.contains("\"$release_tool\" normalize-pe"));
        let normalizer = read_anchor("tools/release_artifacts.py");
        for needle in ["TimeDateStamp", "RSDS", "def normalize_pe", "def pe_fields"] {
            assert!(
                normalizer.contains(needle),
                "release helper missing the PE normalization leg: {needle}"
            );
        }
        // linux-guest: Buildroot's setlocalversion walks up into the
        // enclosing repo's git describe → gcc --with-pkgversion bakes
        // the enclosing HEAD into every artefact. The recipe must
        // carry the .git sentinel and the reproducible config.
        let lg = read_anchor("tools/linux-guest/build.sh");
        for needle in [".git", "setlocalversion", "pkgversion"] {
            assert!(
                lg.contains(needle),
                "linux-guest recipe missing the setlocalversion sentinel: {needle}"
            );
        }
        let dc = read_anchor("tools/linux-guest/defconfig");
        assert!(
            dc.contains("BR2_REPRODUCIBLE=y"),
            "defconfig lost BR2_REPRODUCIBLE — initramfs/bzImage mtimes would drift"
        );
    }

    #[test]
    fn script_profiles_the_optional_assistant() {
        let s = script();
        for needle in ["--no-assistant", "stories260k.gguf", "--model-file"] {
            assert!(
                s.contains(needle),
                "assistant profile leg missing: {needle}"
            );
        }
    }

    #[test]
    fn release_doc_exists_with_the_artefact_list() {
        let meta = std::fs::metadata(anchor_path(DOC));
        assert!(meta.is_ok(), "docs/ring0/RELEASE-1.0.md is absent");
        let d = read_anchor(DOC);
        for needle in [
            "BOOTX64.EFI",
            "kernel.bin",
            "init.elf",
            "initramfs.tar",
            "d1.img",
            "vmm_smoke.elf",
            "bzImage",
            "initramfs.cpio",
            "tools/manifest.py members",
            "never a script-local list",
        ] {
            assert!(d.contains(needle), "RELEASE-1.0 missing artefact: {needle}");
        }
    }

    #[test]
    fn release_doc_names_the_input_pins() {
        let d = read_anchor(DOC);
        for needle in [
            "rust-toolchain.toml",
            "nightly-2026-09-02",
            "Cargo.lock",
            "OVMF",
            "QEMU",
            "source_commit",
            "pinned",
            "never shipped",
        ] {
            assert!(
                d.contains(needle),
                "RELEASE-1.0 missing input pin: {needle}"
            );
        }
    }

    #[test]
    fn release_doc_carries_the_honesty_ruling_verbatim() {
        let d = read_anchor(DOC);
        // Blockquote wrapping may split the ruling across lines — compare
        // on whitespace-normalized text so the check is on words, not layout.
        let flat: String = d
            .split_whitespace()
            .filter(|t| *t != ">")
            .collect::<Vec<_>>()
            .join(" ");
        // P42-R2's normative sentences, verbatim.
        for needle in [
            "the manifest is the artefact a future key signs",
            "1.0 does not claim a signature it cannot produce",
            "byte-identical across two builds",
            "rebuild-from-inputs",
            "named bound",
            "Cryptographic signing",
        ] {
            assert!(
                flat.contains(needle),
                "RELEASE-1.0 missing the P42-R2 honesty ruling: {needle}"
            );
        }
    }

    #[test]
    fn sidecar_records_the_real_run_and_verify() {
        let meta = std::fs::metadata(anchor_path(SIDECAR));
        assert!(meta.is_ok(), "the r42-3-release.cmd.txt sidecar is absent");
        let s = read_anchor(SIDECAR);
        // The lane's own run must be recorded: the manifest's artefact
        // lines and the verify verdict embedded verbatim.
        for needle in [
            "MANIFEST.sha256",
            "BOOTX64.EFI",
            "kernel.bin",
            "initramfs.tar",
            "d1.img",
            "vmm_smoke.elf",
            "bzImage",
            "initramfs.cpio",
            "[VERIFY] PASS",
        ] {
            assert!(
                s.contains(needle),
                "sidecar missing real-run evidence: {needle}"
            );
        }
    }

    #[test]
    fn ledger_row_at_end() {
        let plan = read_anchor(PLAN);
        let ledger = plan
            .split("## Ledger")
            .nth(1)
            .expect("ledger missing")
            .split("## Sign-off")
            .next()
            .expect("sign-off missing");
        let row = ledger
            .lines()
            .find(|l| l.starts_with("| 42.3 |"))
            .expect("ledger missing the 42.3 row");
        assert!(
            row.contains("done") && row.contains("phase42 42.3:"),
            "the 42.3 ledger row is incomplete: {row}"
        );
        // END-appended at lane time → ordinal on the merged ledger: only
        // the phase's later rows (42.4..42.6, 42-rev, 42-corr) may ever
        // follow it, never another phase's (same whitelist as r42_4/r42_5).
        let tail = ledger.split("| 42.3 |").nth(1).unwrap_or("");
        for id in tail
            .lines()
            .filter_map(|l| l.strip_prefix("| ").and_then(|r| r.split(" |").next()))
        {
            assert!(
                matches!(
                    id.trim(),
                    "42.4" | "42.5" | "42.6" | "42-rev" | "42-corr" | "ARCHITECT" | "Architect"
                ) || id.starts_with("ARCHITECT"),
                "unexpected ledger row after 42.3's: {id}"
            );
        }
    }
}
