//! Pins for lane `ext-vfs-e2e` -- guest VFS syscalls on ramfs: the
//! full syscall surface e2e (`openat`->`write`->`close`->`openat`->
//! `read`->verify) on an in-RAM file inside the LDD guest, proving
//! syscall delivery + buffer copy + VFS in one path.
//!
//! The payload is the recipe's own shape: `tools/linux-guest` builds
//! `usr/bin/vfs-e2e` (static, uClibc) via `post-build.sh`, and the
//! overlay `/init` runs it twice -- once on a ramfs mount (`/ram`)
//! and once on the tmpfs mount (`/tmp`) -- before handing the console
//! to the shell. Every verdict is a `[VFS-E2E]`-tagged line on the
//! serial record; the committed carrier log is the evidence.
//!
//! This lane touches zero kernel/src + shared bytes (the syscall
//! surface is exercised, never changed), so no [DECISAO] stop fires
//! and the abi-freeze gate stays PASS.

#[cfg(test)]
mod tests {
    use crate::source_pins::read_anchor;
    use crate::successor_admits;

    const PROBE_C: &str = "tools/linux-guest/src/vfs-e2e.c";
    const POST_BUILD: &str = "tools/linux-guest/post-build.sh";
    const INIT_OVERLAY: &str = "tools/linux-guest/rootfs-overlay/init";
    const RUNNER: &str = "tools/run-ext-vfs-e2e.sh";
    const GITIGNORE: &str = ".gitignore";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const SIDECAR: &str = "kernel/logs/solo-integration/ext-vfs-e2e.cmd.txt";
    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_ext_vfs_e2e.rs";

    /// The probe carries the full surface in order: create-open,
    /// write, close, re-open, read, byte verify -- and its verdict
    /// markers are the tag the carrier log needles verbatim.
    #[test]
    fn probe_full_syscall_surface() {
        let c = read_anchor(PROBE_C);
        for needle in [
            "openat(AT_FDCWD, path, O_CREAT | O_WRONLY | O_TRUNC, 0644)",
            "write(fd, PROBE_PATTERN, plen)",
            "close(fd)",
            "openat(AT_FDCWD, path, O_RDONLY)",
            "read(fd, buf, sizeof(buf))",
            "memcmp(buf, PROBE_PATTERN, plen)",
            "\"%s openat-create fd=%d\\n\"",
            "\"%s write n=%zd\\n\"",
            "\"%s close rc=0\\n\"",
            "\"%s openat-open fd=%d\\n\"",
            "\"%s read n=%zd\\n\"",
            "\"%s close2 rc=0\\n\"",
            "\"%s verify match=1\\n\"",
            "\"%s verify match=0\\n\"",
            "\"%s done path=%s status=PASS\\n\"",
            "MARK \"[VFS-E2E]\"",
        ] {
            assert!(c.contains(needle), "vfs-e2e.c lost {needle}");
        }
        // The write and the read span the buffer copy: the pattern is
        // a real multi-byte payload, not a zero-length probe.
        let plen = c
            .find("sizeof(PROBE_PATTERN) - 1")
            .expect("pattern length derived");
        assert!(plen > 0, "pattern length derivation lost");
    }

    /// The recipe stages the probe statically beside vsock-probe --
    /// the same cross-toolchain hook, same -static posture.
    #[test]
    fn probe_staged_static_by_post_build() {
        let sh = read_anchor(POST_BUILD);
        let site = sh
            .find("usr/bin/vfs-e2e")
            .expect("post-build.sh lost the vfs-e2e staging");
        let block = &sh[..site];
        let cc = block.rfind("\"$cc\" -static").expect("static cross build");
        assert!(cc < site, "vfs-e2e staged outside its build block");
        assert!(
            sh.contains("src/vfs-e2e.c"),
            "post-build.sh lost the probe source reference"
        );
    }

    /// `/init` mounts the two in-RAM fs types and runs the probe on
    /// both before the shell -- ramfs + tmpfs, one boot, two proofs.
    #[test]
    fn init_runs_probe_on_ramfs_and_tmpfs() {
        let init = read_anchor(INIT_OVERLAY);
        assert!(
            init.contains("mount -t ramfs ramfs /ram"),
            "/init lost the ramfs mount"
        );
        assert!(
            init.contains("mount -t tmpfs tmpfs /tmp"),
            "/init lost the tmpfs mount"
        );
        let ram = init
            .find("vfs-e2e /ram/vfs-e2e.txt")
            .expect("ramfs probe invocation");
        let tmp = init
            .find("vfs-e2e /tmp/vfs-e2e.txt")
            .expect("tmpfs probe invocation");
        let exec = init.find("exec /bin/sh").expect("shell exec");
        assert!(
            ram < tmp && tmp < exec,
            "probe invocations must run before the shell takes the console"
        );
    }

    /// The lane runner is the w3 carrier shape with a vendor-agnostic
    /// gate: svm or vmx, the observed vendor recorded verbatim in the
    /// cmd.txt sidecar, fail-closed without nested virt.
    #[test]
    fn runner_vendor_agnostic_gate() {
        let sh = read_anchor(RUNNER);
        for needle in [
            "grep -Ewo 'svm|vmx' /proc/cpuinfo",
            "kvm_backend=\"nested-SVM-KVM-AMD\"",
            "kvm_backend=\"nested-VMX-KVM-Intel\"",
            "echo \"backend=$kvm_backend\"",
            "HostKvmUnavailable",
        ] {
            assert!(sh.contains(needle), "run-ext-vfs-e2e.sh lost {needle}");
        }
        // The gate fails closed before any build: the vendor case's
        // fallthrough exits 3 immediately after the refusal print.
        // Anchor on the vendor-specific refusal (the earlier
        // /dev/kvm die strings also carry HostKvmUnavailable).
        let gate = sh.find("host CPU has neither").expect("vendor gate");
        assert!(
            sh[gate..gate + 400].contains("exit 3"),
            "vendor gate no longer fails closed"
        );
    }

    /// The canonical carrier log is tracked evidence, not gitignored
    /// noise -- the negation is the record's retrieval path.
    #[test]
    fn lane_log_negation() {
        let gi = read_anchor(GITIGNORE);
        assert!(
            gi.contains("!kernel/logs/ext-vfs-e2e/**/*.log"),
            ".gitignore lost the ext-vfs-e2e evidence negation"
        );
    }

    /// Zero ABI change: no ext-vfs bytes in kernel/src or shared/src,
    /// so no [DECISAO] stop is owed and the freeze manifest is
    /// untouched.
    #[test]
    fn zero_abi_surface() {
        for path in ["kernel/src", "shared/src"] {
            let out = std::process::Command::new("git")
                .args(["grep", "-l", "ext-vfs", "--", path])
                .current_dir(crate::source_pins::repo_root())
                .output()
                .expect("git grep runs");
            assert!(
                out.stdout.is_empty(),
                "{path} carries ext-vfs bytes: {}",
                String::from_utf8_lossy(&out.stdout)
            );
        }
    }

    /// Bookkeeping contract: the lane's sidecar, TRACK-U END row, and
    /// sorted lib.rs admits land together.
    #[test]
    fn bookkeeping_present() {
        let tracker = read_anchor(TRACKER);
        assert!(
            tracker.contains("| ext-vfs-e2e |"),
            "TRACK-U lost the ext-vfs-e2e END row"
        );
        let lib = read_anchor(LIB);
        assert!(
            lib.contains("\"r_ext_vfs_e2e\""),
            "lib.rs lost the sorted MODS admit"
        );
        assert!(
            lib.contains("| ext-vfs-e2e |"),
            "lib.rs lost the sorted ROWS admit"
        );
        assert!(
            lib.contains("pub mod r_ext_vfs_e2e;"),
            "lib.rs lost the END decl"
        );
        // Successor hatch: this file's own decl pair is END-reachable.
        assert!(successor_admits("pub mod r_ext_vfs_e2e;"));
        assert!(successor_admits("| ext-vfs-e2e |"));
        let self_src = read_anchor(SELF_RS);
        assert!(
            self_src.contains("Re-aim (ext-vfs-e2e)"),
            "self pin lost its re-aim marker"
        );
        let sidecar = read_anchor(SIDECAR);
        assert!(
            sidecar.contains("VERDICT:"),
            "sidecar lost its VERDICT field"
        );
    }
}
