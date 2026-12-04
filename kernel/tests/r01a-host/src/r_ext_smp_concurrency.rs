//! Source-executed concurrent products. Existing products retain their pins.
#[cfg(test)]
mod tests {
    use std::{fs, path::PathBuf, process::Command, sync::OnceLock};
    fn root() -> PathBuf {
        std::env::var_os("R01A_HOST_REPO_ROOT")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../.."))
    }
    fn source(path: &str) -> String {
        fs::read_to_string(root().join(path)).unwrap()
    }
    fn function(s: &str, name: &str) -> String {
        let start = s.find(name).unwrap();
        let body = start + s[start..].find('{').unwrap();
        let mut depth = 0;
        for (i, ch) in s[body..].char_indices() {
            if ch == '{' {
                depth += 1;
            } else if ch == '}' {
                depth -= 1;
                if depth == 0 {
                    return s[start..body + i + 1].to_owned();
                }
            }
        }
        panic!("unclosed {name}")
    }
    fn svm_projection() -> String {
        let svm = source("kernel/src/arch/x86_64/svm.rs");
        let vm = source("kernel/src/vm.rs");
        let mut code=String::from("mod svm_live { #[derive(Debug)] struct SvmError; struct VmcbPage { bytes:[u8;4096] } impl VmcbPage { fn read_u32(&self,o:usize)->Result<u32,SvmError>{Ok(u32::from_le_bytes(self.bytes[o..o+4].try_into().unwrap()))} fn write_u32(&mut self,o:usize,v:u32)->Result<(),SvmError>{self.bytes[o..o+4].copy_from_slice(&v.to_le_bytes());Ok(())} fn write_u64(&mut self,o:usize,v:u64)->Result<(),SvmError>{self.bytes[o..o+8].copy_from_slice(&v.to_le_bytes());Ok(())}\n");
        code.push_str(&function(&svm, "pub fn set_guest_efer("));
        code.push_str(&function(&svm, "pub(crate) fn set_intr_intercepts("));
        code.push_str("}\n");
        for name in [
            "VMCB_SAVE_EFER",
            "EFER_SVME",
            "VMCB_CONTROL_INTERCEPT_MISC1",
            "VMCB_CONTROL_INTERCEPT_MISC2",
            "SVM_INTERCEPT_INTR",
            "SVM_INTERCEPT_NMI",
            "INTR_MISC1_INTERCEPTS",
        ] {
            let start = svm.find(&format!("const {name}:")).unwrap();
            let end = start + svm[start..].find(';').unwrap() + 1;
            code.push_str(&svm[start..end]);
            code.push('\n');
        }
        for name in ["CPUID", "HLT", "IOIO", "MSR"] {
            let start = vm.find(&format!("pub const VM_SVM_EXIT_{name}:")).unwrap();
            let end = start + vm[start..].find(';').unwrap() + 1;
            code.push_str(&vm[start..end]);
            code.push('\n');
        }
        code.push_str(&function(&vm, "pub const fn svm_exit_advances_rip("));
        code.push_str("pub fn run() {let mut cases=0;for mask in 0..4096u32 {let mut v=VmcbPage{bytes:[0;4096]};v.write_u32(0x0c,mask<<2).unwrap();v.write_u32(0x10,0xa5a50003).unwrap();v.set_intr_intercepts().unwrap();assert_eq!(v.read_u32(0x0c).unwrap(),(mask<<2)|3);assert_eq!(v.read_u32(0x10).unwrap(),0xa5a50003);cases+=1;} for value in [0,0x100,0x901,0xd01,u64::MAX] {let mut v=VmcbPage{bytes:[0;4096]};v.set_guest_efer(value).unwrap();let actual=u64::from_le_bytes(v.bytes[0x4d0..0x4d8].try_into().unwrap());assert_eq!(actual,value|0x1000);cases+=1;} for code in 0..=0x400 {assert_eq!(svm_exit_advances_rip(code),[0x72,0x78,0x7b,0x7c].contains(&code));cases+=1;} println!(\"SVM fixed witnesses: {cases} cases; INTR/NMI at 0x0c bits0/1; MISC2 preserved; guest SVME preserved; instruction-only NRIP predicate\");} } fn svm_defects(){svm_live::run();}\n");
        code
    }
    fn engine() -> &'static PathBuf {
        static BUILT: OnceLock<PathBuf> = OnceLock::new();
        BUILT.get_or_init(|| {
            crate::r_ext_vcpu_init::tests::scenario("registers");
            let mut code = source("target/ext-vcpu-init-host/transitions.rs")
                .replace("fn main()", "fn prior_concurrency_main()");
            let anchor = "pub fn init_roundtrip(block: u64, paging: bool)";
            assert_eq!(code.matches(anchor).count(), 1);
            code = code.replace(
                anchor,
                &format!(
                    "{}\n{anchor}",
                    source("kernel/logs/ext-smp-concurrency/vmcs-concurrent.rs")
                ),
            );
            code.push_str("\nmod guest_apic {\n");
            code.push_str(
                &source("kernel/src/guest_apic.rs")
                    .lines()
                    .filter(|l| !l.starts_with("//!"))
                    .collect::<Vec<_>>()
                    .join("\n"),
            );
            code.push_str("\n}\n");
            code.push_str("\nmod bus_proof {\n");
            code.push_str(
                &source("kernel/logs/ext-smp-concurrency/bus-products.rs")
                    .replace("use guest_apic::", "use crate::guest_apic::")
                    .replace("fn destination_cases()", "pub fn destination_cases()")
                    .replace("fn lost_wakeup()", "pub fn lost_wakeup()")
                    .replace("fn main()", "fn bus_main()"),
            );
            code.push_str("\n}\n");
            code.push_str(&svm_projection());
            code.push_str(&source(
                "kernel/logs/ext-smp-concurrency/concurrent-products.rs",
            ));
            let dir = root().join("target/ext-smp-concurrency-host");
            fs::create_dir_all(&dir).unwrap();
            fs::write(dir.join("transitions.rs"), code).unwrap();
            let out = Command::new("rustc")
                .args([
                    "--edition=2021",
                    "-Awarnings",
                    "-O",
                    "--cfg",
                    "feature=\"hypervisor-vmx\"",
                ])
                .arg(dir.join("transitions.rs"))
                .arg("-o")
                .arg(dir.join("transitions"))
                .output()
                .unwrap();
            assert!(
                out.status.success(),
                "{}",
                String::from_utf8_lossy(&out.stderr)
            );
            dir.join("transitions")
        })
    }
    fn scenario(name: &str) -> String {
        let out = Command::new(engine()).arg(name).output().unwrap();
        let text = String::from_utf8(out.stdout).unwrap();
        print!("{text}");
        assert!(
            out.status.success(),
            "{name}: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        text
    }
    #[test]
    fn destination_scope_all_vectors_and_shorthands() {
        assert!(scenario("destination").contains("0 recipient mismatches"));
    }
    #[test]
    fn hlt_entry_exit_park_failure_race() {
        assert!(scenario("wake").contains("0 lost-wakeup edges"));
    }
    #[test]
    fn concurrent_init_pending_staged_tail_and_bus() {
        assert!(scenario("delivery").contains("0 sibling contamination"));
    }
    #[test]
    fn concurrent_vmcs_switch_capture_reauthor() {
        assert!(scenario("vmcs").contains("0 sibling image writes"));
    }
    #[test]
    fn defect_svm_invalid_efer_wrong_intercept_word_and_missing_retirement() {
        assert!(scenario("defects").contains("SVM fixed witnesses"));
    }
    #[test]
    fn defect_svm_sibling_virq_survives_drained_shared_shadow() {
        let _generator_turn = crate::source_pins::generator_turn();
        let out = Command::new("python3")
            .arg(root().join("tools/check-ext-smp-defects.py"))
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
        let text = String::from_utf8(out.stdout).unwrap();
        assert!(text.contains("fixed-state witness sibling-virq: PASS"));
    }
    #[test]
    fn carrier_source_attribution_and_checked_page_evidence() {
        let _generator_turn = crate::source_pins::generator_turn();
        let out = Command::new("python3")
            .arg(root().join("tools/check-ext-smp-carrier.py"))
            .arg(root().join("kernel/logs/ext-smp-concurrency/svm-exclusive-carrier.log"))
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
        let text = String::from_utf8(out.stdout).unwrap();
        let hash = "b1de7b2da2ca693a23bac83e805faee54176132869a7ded116870bfe17e7c94d";
        assert!(text.contains(hash));
        assert!(source("docs/tracku/EXT_SMP_CONCURRENCY.md").contains(hash));
        assert!(text.contains("hardware-source-switches=47"));
    }
    #[test]
    fn production_serialization_and_hlt_hooks() {
        let run = source("kernel/src/arch/x86_64/vmxrun.rs");
        let cap = source("kernel/src/cap/space.rs");
        let vm = source("kernel/src/vm.rs");
        let runtime = source("kernel/src/vm/guest_apic_runtime.rs");
        let run = function(&run, "pub(crate) fn vcpu_run(");
        assert!(
            run.find("VMX_RUN_GATE.lock()").unwrap() < run.find("ensure_current_vmcs").unwrap()
        );
        assert!(run.contains("apic_claim.complete") && run.contains("inject_vector.is_some()"));
        let op = function(&cap, "pub(crate) fn vm_vcpu_init(");
        assert!(op.find(".lock()").unwrap() < op.find("bus.reset_target").unwrap());
        assert!(op.find("init_vcpu_delivery").unwrap() < op.find("bus.reset_target").unwrap());
        assert!(
            vm.find("guest_apic_runtime::sleeping").unwrap()
                < vm.find("entered_backend = true;").unwrap()
        );
        assert!(runtime.contains("impl Drop for Claim") && runtime.contains(".failed(event)"));
    }
}
