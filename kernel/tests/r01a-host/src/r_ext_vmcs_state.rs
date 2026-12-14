//! Reuse the SMP extractor; execute the live image, capture, restore and CR folds.

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::PathBuf;
    use std::process::Command;
    use std::sync::OnceLock;

    fn root() -> PathBuf {
        PathBuf::from(std::env::var_os("R01A_HOST_REPO_ROOT").unwrap())
    }

    fn source(path: &str) -> String {
        fs::read_to_string(root().join(path)).unwrap()
    }

    fn function<'a>(s: &'a str, name: &str) -> &'a str {
        let start = s.find(name).unwrap_or_else(|| panic!("missing {name}"));
        let body = start + s[start..].find('{').unwrap();
        let mut depth = 0;
        for (offset, ch) in s[body..].char_indices() {
            match ch {
                '{' => depth += 1,
                '}' => {
                    depth -= 1;
                    if depth == 0 {
                        return &s[start..body + offset + 1];
                    }
                }
                _ => {}
            }
        }
        panic!("unclosed {name}")
    }

    fn projection() -> String {
        let vm = source("kernel/src/vm.rs");
        let backend = source("kernel/src/arch/x86_64/vmx.rs");
        let run = source("kernel/src/arch/x86_64/vmxrun.rs");
        let abi = source("kernel/src/syscall/abi.rs");
        let mut p = String::from("mod syscall {\n");
        for line in abi.lines().filter(|l| {
            l.starts_with("pub const VCPU_SREG_") || l.starts_with("pub const VCPU_REG_END:")
        }) {
            p.push_str(line);
            p.push('\n');
        }
        p.push_str("}\nmod parked_image { pub const VCPU_SREG_IMAGE_LEN: usize = 40;\n");
        for line in vm.lines().filter(|l| l.starts_with("pub const SREG_AR_")) {
            p.push_str(line);
            p.push('\n');
        }
        for anchor in [
            "pub(crate) struct VmxGuestState {",
            "pub struct VcpuSregImage {",
        ] {
            p.push_str("#[derive(Debug)]\n");
            p.push_str(function(&vm, anchor));
            p.push('\n');
        }
        p.push_str(function(&vm, "impl VcpuSregImage {"));
        p.push_str("}\nmod projected { use super::parked_image as vm;\n");
        p.push_str(&source("kernel/logs/ext-vmcs-state/register-bank.rs"));
        for line in backend.lines().filter(|l| {
            (l.starts_with("const VMCS_")
                || l.starts_with("pub(crate) const VMCS_")
                || l.starts_with("const IA32_VMX_CR")
                || l.starts_with("const CR0_")
                || l.starts_with("const CR4_")
                || l.starts_with("const EFER_")
                || l.starts_with("pub(crate) const EFER_"))
                && l.ends_with(';')
        }) {
            p.push_str(line);
            p.push('\n');
        }
        let fields = &backend[backend.find("const SREG_VMCS_FIELDS:").unwrap()..];
        p.push_str(&fields[..fields.find("];\n").unwrap() + 3]);
        for anchor in [
            "fn sreg_field_name(",
            "fn sreg_shadow_field(",
            "fn sreg_effective(",
            "fn sync_ia32e_entry_bit(",
            "pub(crate) fn emulate_cr0_write(",
            "pub(crate) fn emulate_cr4_write(",
            "pub(crate) fn configure_vmcs_guest_state(",
            "pub(crate) fn apply_sregs_to_vmcs(",
            "pub(crate) fn sync_sregs_from_vmcs(",
        ] {
            p.push_str(function(&backend, anchor));
            p.push('\n');
        }
        let capture = run.find("vmx::sync_sregs_from_vmcs(").unwrap();
        assert_eq!(run.matches("vmx::sync_sregs_from_vmcs(").count(), 1);
        assert!(capture > run.find("vmx::emulate_cr0_write(value)").unwrap());
        assert!(capture > run.find("vmx::emulate_cr4_write(value)").unwrap());
        // Re-aim (orch4-triage): the retire moved AFTER the sregs capture
        // (w25-fix-vmexit-dispatch F-VXD-6 "retire is the LAST fallible emulation";
        // 4763440fd F-VR-1 re-folds regs.rip post-retire), so the capture now
        // precedes advance_guest_rip.
        assert!(capture < run.find("vmx::advance_guest_rip()").unwrap());
        assert!(
            run.find("vmx::sync_regs_from_vmcs(regs, &frame)").unwrap()
                < run.find("vmx::advance_guest_rip()").unwrap()
        );
        p.push_str(&source("kernel/logs/ext-vmcs-state/register-roundtrip.rs"));
        p.push_str("}\n");
        p.push_str(&source("kernel/logs/ext-vmcs-state/lifecycle.rs"));
        p.replace("crate::vm::", "crate::parked_image::")
    }

    fn engine() -> &'static PathBuf {
        static ENGINE: OnceLock<PathBuf> = OnceLock::new();
        ENGINE.get_or_init(|| {
            let prior = source("kernel/tests/r01a-host/src/r_ext_smp_ipi.rs");
            let support = &prior[prior.find("    fn root()").unwrap()
                ..prior.find("    fn scenario(").unwrap()];
            let lifecycle = prior.split_once("const LIFECYCLE: &str = r#\"").unwrap().1
                .split_once("\"#;").unwrap().0;
            let support = support.replace("target/ext-smp-ipi-host", "target/ext-vmcs-state-host")
                .replace(
                    "code.push_str(&source(\"kernel/logs/ext-smp-ipi-audit/two-vcpu.rs\"));",
                    "code.push_str(&source(\"kernel/logs/ext-smp-ipi-audit/two-vcpu.rs\").replace(\"fn main()\", \"fn prior_main()\")); code.push_str(PROJECTION);",
                );
            assert!(support.contains("code.push_str(PROJECTION)"));
            let dir = root().join("target/ext-vmcs-state-driver");
            fs::create_dir_all(&dir).unwrap();
            let driver = format!(
                "use std::{{fs,path::PathBuf,process::Command,sync::OnceLock}};\nconst LIFECYCLE: &str = {lifecycle:?};\nconst PROJECTION: &str = {:?};\n{support}\nfn main() {{println!(\"{{}}\", engine().display());}}\n",
                projection()
            );
            fs::write(dir.join("driver.rs"), driver).unwrap();
            let build = Command::new("rustc").args(["--edition=2021", "-Awarnings"])
                .env("CARGO_MANIFEST_DIR", root().join("kernel/tests/r01a-host"))
                .arg(dir.join("driver.rs")).arg("-o").arg(dir.join("driver"))
                .output().unwrap();
            assert!(build.status.success(), "{}", String::from_utf8_lossy(&build.stderr));
            let generated = Command::new(dir.join("driver")).output().unwrap();
            assert!(generated.status.success(), "{}", String::from_utf8_lossy(&generated.stderr));
            PathBuf::from(String::from_utf8(generated.stdout).unwrap().trim())
        })
    }

    fn scenario(name: &str) -> String {
        let output = Command::new(engine()).arg(name).output().unwrap();
        let text = String::from_utf8(output.stdout).unwrap();
        print!("{text}");
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        text
    }

    #[test]
    fn live_capture_restore_and_cr_folds_rederive() {
        assert!(scenario("registers").contains("72 checks; 9 fields; 2 CPUs"));
    }

    #[test]
    fn lifecycle_with_nmi_and_cr_folds_exhausts() {
        assert!(scenario("state").contains(
            "1394 states; 10261 transitions; 0 nested-NMI violations; 0 stale-CR restores"
        ));
    }

    #[test]
    fn all_prior_graph_products_rederive_with_counts() {
        for (name, count) in [
            (
                "delivery",
                // Re-aim (orch4-vcpux): 4178/289896 -> 8232/571200; F-IRQ-7 per-destination
                // door state (4d45dd1ae) enlarges the delivery closure.
                "8232 CPU-symmetric two-vCPU states; 571200 attempted transitions",
            ),
            ("locks", "244 states; 710 transitions"),
            ("ipi", "7 states; 4032 transitions"),
            ("reflection", "256 cases"),
            ("capacity", "2040 cases"),
            (
                "vmcs_switch",
                "354 states; 1408 transitions; 0 nested-NMI violations",
            ),
        ] {
            assert!(scenario(name).contains(count));
        }
    }

    #[test]
    fn carrier_removes_the_same_exit_cr0_efer_split() {
        let log = source("kernel/logs/ext-vmcs-state/carrier.log");
        let marker = "[HYP] w7 entry image: efer=0xd01 entry_ctls=0x13fb cr0=0x80050033 cr4=0x20b0 cs.ar=0xc09b";
        let witness = log.split_once(marker).unwrap().1;
        assert!(witness.lines().nth(1).unwrap().contains("ext-smp AP exit: n=10 kind=0xf p0=0x1c p1=0x0 rip=0x99fd5 cr0=0x80050033 efer=0xd01 cs=0x8"));
        assert!(log.contains("ext-smp done: icr=4 init=1 deassert=1 sipi=2 drop=1 vector=0x99 bsp-attempts=3540 bsp-exits=3540 ap-attempts=36 ap-exits=36 ap-failures=0 rip-changes=30 protected=1 long=1 cpl3=0 bound=entry-budget"));
        assert!(log.contains(
            "ext-smp AP exit: n=11 kind=0x5 p0=0xc000008000000000 p1=0x0 rip=0xffffffff812a058b"
        ));
        assert!(log.contains("[vmm_smoke] exiting; teardown via SYS_PROCESS_EXIT"));
    }

    #[test]
    fn bookkeeping_and_evidence_are_ascii() {
        let lib = source("kernel/tests/r01a-host/src/lib.rs");
        assert!(lib.trim_end().ends_with("pub mod r_ext_vmcs_state;"));
        let ledger = source("TRACK-U-NATIVE-USERLAND.md");
        assert!(ledger
            .lines()
            .last()
            .unwrap()
            .starts_with("| ext-vmcs-state |"));
        assert_eq!(ledger.matches("| ext-vmcs-state |").count(), 1);
        for file in [
            "kernel/logs/ext-vmcs-state/carrier.log",
            "kernel/logs/ext-vmcs-state/graph.log",
            "kernel/logs/ext-vmcs-state/transitions.rs",
            "kernel/logs/solo-integration/ext-vmcs-state.cmd.txt",
            "docs/tracku/EXT_VMCS_STATE.md",
        ] {
            assert!(source(file).is_ascii(), "{file}");
        }
    }
}
