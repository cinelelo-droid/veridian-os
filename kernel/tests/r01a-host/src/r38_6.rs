//! Phase 38.6 (p38/6-linuxguest): the `tools/linux-guest/` image
//! recipe — Buildroot defconfig + initramfs assembly producing a
//! bootable Linux guest image for the LDD legs (the apps layer the
//! roadmap's 38.5 names). Structural pins only: the recipe files
//! exist with the declared grammar (defconfig selects the pinned
//! Buildroot config and names the virtio devices ARCH-DECISION-3's
//! R-LDD-3 requires via the kernel fragment; build.sh is executable
//! and pins buildroot-2026.08 + sha256; README names the K boundary —
//! image building is evidence-of-recipe (H), the guest booting under
//! the LDD is 38-K-2, never claimed). The recipe carries zero
//! in-kernel device models — guest userspace only, the Phase-39
//! removal boundary stays clean. Read files, assert structure — no
//! behaviour execution (the r37_5 pattern).

#[cfg(test)]
mod tests {
    use crate::source_pins::{read_anchor, repo_root};

    /// The recipe files exist with the declared grammar: defconfig
    /// targets x86_64, pins the kernel fragment + rootfs overlay +
    /// post-build hook, picks the uClibc static toolchain and the
    /// cpio initramfs output — and selects the kernel itself.
    #[test]
    fn recipe_files_exist_with_declared_grammar() {
        let defconfig = read_anchor("tools/linux-guest/defconfig");
        for needle in [
            "BR2_x86_64=y",
            "BR2_TOOLCHAIN_BUILDROOT_UCLIBC=y",
            "BR2_STATIC_LIBS=y",
            "BR2_INIT_BUSYBOX=y",
            "BR2_PACKAGE_BUSYBOX=y",
            "BR2_LINUX_KERNEL=y",
            "BR2_LINUX_KERNEL_LATEST_VERSION=y",
            "BR2_LINUX_KERNEL_CONFIG_FRAGMENT_FILES=\"board/veridian-ldd/linux.fragment\"",
            "BR2_LINUX_KERNEL_BZIMAGE=y",
            "BR2_TARGET_ROOTFS_CPIO=y",
            "BR2_ROOTFS_OVERLAY=\"board/veridian-ldd/rootfs-overlay\"",
            "BR2_ROOTFS_POST_BUILD_SCRIPT=\"board/veridian-ldd/post-build.sh\"",
        ] {
            assert!(
                defconfig.contains(needle),
                "tools/linux-guest/defconfig missing `{needle}`"
            );
        }

        // the staged board files the defconfig points at all exist
        for anchor in [
            "tools/linux-guest/linux.fragment",
            "tools/linux-guest/post-build.sh",
            "tools/linux-guest/rootfs-overlay/init",
            "tools/linux-guest/src/vsock-probe.c",
            "tools/linux-guest/README.md",
            "tools/linux-guest/build.sh",
        ] {
            read_anchor(anchor); // AnchorError if absent
        }
    }

    /// The kernel fragment names every virtio device ARCH-DECISION-3's
    /// R-LDD-3 set requires (console/vsock/blk/net/gpu/input) plus the
    /// e1000e NIC the K-runner pt-delta presents — and the console
    /// plumbing that makes hvc0 reachable.
    #[test]
    fn kernel_fragment_names_the_r_ldd_3_device_set() {
        let frag = read_anchor("tools/linux-guest/linux.fragment");
        for needle in [
            // virtio transport + the R-LDD-3 device set
            "CONFIG_VIRTIO_PCI=y",
            "CONFIG_VIRTIO_BLK=y",
            "CONFIG_VIRTIO_NET=y",
            "CONFIG_VIRTIO_CONSOLE=y",
            "CONFIG_VIRTIO_VSOCKETS=y",
            "CONFIG_VIRTIO_VSOCKETS_COMMON=y",
            "CONFIG_VSOCKETS=y",
            "CONFIG_DRM_VIRTIO_GPU=y",
            "CONFIG_VIRTIO_INPUT=y",
            // hvc0 reachable — the modeled 0x1043 leg's guest half
            "CONFIG_HVC_DRIVER=y",
            "CONFIG_HVC_IRQ=y",
            // the K-runner's pt-delta NIC (record id 0x1000)
            "CONFIG_E1000E=y",
            // initramfs consumption + guest consoles
            "CONFIG_BLK_DEV_INITRD=y",
            "CONFIG_DEVTMPFS=y",
            "CONFIG_SERIAL_8250=y",
            "CONFIG_SERIAL_8250_CONSOLE=y",
            // the built-in fallback cmdline carrying the console set
            "CONFIG_CMDLINE_BOOL=y",
            "console=tty0 console=ttyS0 console=hvc0",
        ] {
            assert!(
                frag.contains(needle),
                "linux.fragment missing `{needle}`"
            );
        }
    }

    /// build.sh is executable and pins the released Buildroot version
    /// (≥7 days old at pin time) with its sha256 — plus the expected-
    /// outputs record the r37-k runner consumes.
    #[test]
    fn build_sh_executable_and_pins_the_buildroot_version() {
        let path = repo_root().join("tools/linux-guest/build.sh");
        let meta = std::fs::metadata(&path)
            .unwrap_or_else(|e| panic!("build.sh unreadable at {path:?}: {e}"));
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert!(
                meta.permissions().mode() & 0o111 != 0,
                "build.sh must be executable"
            );
        }
        let script = read_anchor("tools/linux-guest/build.sh");
        for needle in [
            "BUILDROOT_VERSION=\"2026.08\"",
            "buildroot.org/downloads/${BUILDROOT_TARBALL}",
            "87aaca4164ea9d5c8085854953018263f7963f07c22e73a2a2185cc98c581c34",
            "target/linux-guest/bzImage",
            "target/linux-guest/initramfs.cpio",
            // 39.4: the K-leg consumer is recorded retired-verbatim —
            // the mode string stays in the record (never a live path).
            "retired by Phase 39.4",
            "kept-test-infrastructure",
        ] {
            assert!(
                script.contains(needle),
                "build.sh missing `{needle}`"
            );
        }
    }

    /// README names the honest boundary verbatim: the image building
    /// is evidence-of-recipe; the guest booting under the LDD is
    /// K (38-K-2); the recipe is the adoption-bridge layer per
    /// ARCH-DECISION-3; the vbridge absence is recorded, never
    /// fabricated.
    #[test]
    fn readme_names_the_k_boundary_and_adoption_bridge() {
        let readme = read_anchor("tools/linux-guest/README.md");
        for needle in [
            "38-K-2",
            "evidence-of-recipe",
            "never claimed",
            "ARCH-DECISION-3",
            "adoption-bridge",
            "vbridge",
            "VBRIDGE_ELF",
            "vsock-probe",
        ] {
            assert!(
                readme.contains(needle),
                "README.md missing `{needle}`"
            );
        }
        // zero in-kernel device models — the boundary named outright
        assert!(
            readme.contains("zero in-kernel device models")
                || readme.contains("guest userspace only"),
            "README.md must name the zero-device-models boundary"
        );
    }

    /// The guest-side probe carries the named 31-K2 contract shape:
    /// peer-cid 2 / peer-port 1024 defaults, --expect-connect /
    /// --expect-reply flags, AF_VSOCK socket, fixed-pattern tx.
    #[test]
    fn vsock_probe_carries_the_named_contract_shape() {
        let probe = read_anchor("tools/linux-guest/src/vsock-probe.c");
        for needle in [
            "AF_VSOCK",
            "sockaddr_vm",
            "peer_cid",
            "peer_port",
            "--peer-cid",
            "--peer-port",
            "--expect-connect",
            "--expect-reply",
            "[VSOCK-PROBE]",
            "1024",
        ] {
            assert!(
                probe.contains(needle),
                "vsock-probe.c missing `{needle}`"
            );
        }
    }

    /// The post-build hook stages the probe + records the vbridge
    /// absence honestly (never fabricates the guest binary).
    #[test]
    fn post_build_stages_probe_and_records_vbridge_absent() {
        let post = read_anchor("tools/linux-guest/post-build.sh");
        for needle in [
            "vsock-probe",
            "TARGET_DIR",
            "vbridge",
            "absent",
            "[LDD-POST]",
        ] {
            assert!(
                post.contains(needle),
                "post-build.sh missing `{needle}`"
            );
        }
    }

    /// The sidecar records the run verbatim: the pin, the sha256, the
    /// produced pair, the honest boundary, and the host-env root
    /// causes actually hit.
    #[test]
    fn sidecar_records_the_run_verbatim() {
        let sidecar =
            read_anchor("kernel/logs/solo-integration/r38-6-linuxguest.cmd.txt");
        for needle in [
            "buildroot-2026.08",
            "87aaca4164ea9d5c8085854953018263f7963f07c22e73a2a2185cc98c581c34",
            "kernel=7.1.13",
            "bzImage",
            "initramfs.cpio",
            "38-K-2",
            "evidence-of-recipe",
            "vbridge",
            "vsock-probe",
            "phase38 38.6:",
            "BASH_ENV",
            "MAINTAINER=touch",
        ] {
            assert!(
                sidecar.contains(needle),
                "sidecar missing `{needle}`"
            );
        }
    }

    /// The ledger row landed at the plan-table END — after 38.4's row,
    /// before Sign-off — and names the lane's surfaces.
    #[test]
    fn plan_ledger_row_38_6_landed_at_end() {
        let plan = read_anchor("PLAN-PHASE38.md");
        let ledger = plan
            .split("## Ledger")
            .nth(1)
            .expect("PLAN-PHASE38.md missing the ledger section");
        let i4 = ledger.find("| 38.4 |").expect("missing the 38.4 row");
        let i6 = ledger.find("| 38.6 |").expect("missing the 38.6 row");
        assert!(i6 > i4, "38.6 must land after 38.4 — append at END");
        let sign = ledger
            .find("## Sign-off")
            .expect("ledger missing Sign-off tail");
        assert!(i6 < sign, "38.6 row must precede Sign-off");
        for needle in [
            "tools/linux-guest",
            "buildroot-2026.08",
            "vsock-probe",
            "vbridge",
            "38-K-2",
            "r38_6",
            "kernel/logs/solo-integration/r38-6-linuxguest.cmd.txt",
            "`phase38 38.6:`",
        ] {
            assert!(ledger.contains(needle), "38.6 ledger row missing `{needle}`");
        }
    }
}
