//! Two-context extension of the deep audit's executable source slices.

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::PathBuf;
    use std::process::Command;
    use std::sync::OnceLock;

    fn root() -> PathBuf {
        std::env::var_os("R01A_HOST_REPO_ROOT")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../.."))
    }

    fn source(path: &str) -> String {
        fs::read_to_string(root().join(path)).unwrap()
    }

    fn between<'a>(s: &'a str, start: &str, end: &str) -> &'a str {
        let s = &s[s.find(start).unwrap_or_else(|| panic!("missing {start}"))..];
        &s[..s.find(end).unwrap_or_else(|| panic!("missing {end}"))]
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

    fn engine() -> &'static PathBuf {
        static ENGINE: OnceLock<PathBuf> = OnceLock::new();
        ENGINE.get_or_init(|| {
            let audit = source("kernel/tests/r01a-host/src/r_deep_interrupt_audit.rs");
            let prelude = audit.split_once("const PRELUDE: &str = r#\"").unwrap().1;
            let mut code = prelude.split_once("\"#;").unwrap().0.to_owned();
            let vm = source("kernel/src/vm.rs");
            let run = source("kernel/src/arch/x86_64/vmxrun.rs");
            let backend = source("kernel/src/arch/x86_64/vmx.rs");
            let cap = source("kernel/src/cap/space.rs");
            code.push_str(between(
                &run,
                "const W17_STAGED_INJECT_MAX_PARK:",
                "pub(crate) fn vcpu_run",
            ));
            code.push_str("impl VmObject {\n");
            for name in [
                "pub fn inject_interrupt(&mut self, vector:",
                "pub fn inject_pending_demotable(",
                "pub fn inject_occupied(",
                "pub fn inject_demotable(",
                "pub fn inject_interrupt_vcpu(",
                "pub fn reset_delivery_epoch(",
                /* F-IRQ-7 per-CPU destination designation: the door and
                 * inject_interrupt bodies call these; the prelude facade
                 * already models Irq.inject_dest/INJECT_DEST_NONE. */
                "pub fn inject_dest(&self)",
                "pub fn take_inject_dest(&mut self)",            ] {
                code.push_str(function(&vm, name));
            }
            code.push_str("}\nimpl System { fn door(&mut self, vector:u8) -> Result<(),VmmError> { let vm_id=0; let mut latched: std::vec::Vec<_> = self.cpus.iter_mut().map(|c| (c as *mut VcpuObject, ())).collect();\n");
            let door = function(&cap, "pub(crate) fn vm_inject_interrupt(");
            code.push_str(&door[door.find("let pending_demotable =").unwrap()..]);
            code.push_str("}\nfn consume(vcpu:&mut VcpuObject, vm:&mut VmObject, intst:u64, flags:u64) -> Result<Event,VmmError> { vmx::set(intst); let vcpu=vcpu as *mut VcpuObject; let vm=vm as *mut VmObject; let regs=Regs {rflags:flags}; let caps=Caps {int_window:true};\n");
            code.push_str(between(&run, "let (inject_vector, exc, staged_slot)", "// W16 (pf-delivery): delivery-side census"));
            code.push_str("Ok(Event { intr_info, exc_code, inject_vector, exc, deferred_vector, deferred_ext }) }\nfn relatch(vcpu:&mut VcpuObject, event:&Event, reason_surface:bool) { let vcpu=vcpu as *mut VcpuObject; let intr_info=event.intr_info; let inject_vector=event.inject_vector; let exc=event.exc; let entry_failed=true; if reason_surface {\n");
            code.push_str(function(&run, "if entry_failed && intr_info & (1u64 << 31) != 0"));
            code.push_str("} else {\n");
            code.push_str(function(&run[run.find("if status != 0 {").unwrap()..], "if intr_info & (1u64 << 31) != 0"));
            code.push_str("}}\nmod consumer { pub fn cpuid_result(_:u32,_:u32)->(u64,u64,u64,u64) {(0,0,0,0)} }\nmod startup {\n");
            code.push_str(&source("vmm_smoke/src/boot/smp.rs"));
            code.push_str("}\n");
            let first = function(&run, "if first_entry {");
            let config = function(&backend, "pub(crate) fn configure_vmcs_guest_state(");
            let switch_clears = run.contains("let first_entry = vmcs_clear || !")
                && first.contains("configure_vmcs_guest_state")
                && config.contains("vmwrite_checked(VMCS_GUEST_INTERRUPTIBILITY, 0,");
            let post_cr_snapshot = run.rfind("sync_sregs_from_vmcs").unwrap()
                > run.rfind("vmx::emulate_cr4_write").unwrap();
            code.push_str(&format!("const SWITCH_CLEARS:bool={switch_clears};\nconst POST_CR_SNAPSHOT:bool={post_cr_snapshot};\n"));
            code.push_str(LIFECYCLE);
            code.push_str(function(&backend, "pub(crate) fn ensure_current_vmcs("));
            code.push_str(function(&backend, "pub(crate) fn mark_vmcs_launched("));
            code.push_str("}\n");
            code.push_str(&source("kernel/logs/ext-smp-ipi-audit/two-vcpu.rs"));
            let dir = root().join("target/ext-smp-ipi-host");
            fs::create_dir_all(&dir).unwrap();
            let input = dir.join("transitions.rs");
            let output = dir.join("transitions");
            fs::write(&input, code).unwrap();
            let result = Command::new("rustc")
                .args(["--edition=2021", "--cfg", "feature=\"hypervisor-vmx\"", "-O"])
                .arg(&input)
                .arg("-o")
                .arg(&output)
                .output()
                .unwrap();
            assert!(result.status.success(), "{}", String::from_utf8_lossy(&result.stderr));
            output
        })
    }

    fn scenario(name: &str) {
        if name == "init_clear" {
            crate::r_ext_vcpu_init::tests::scenario("init_fixed");
            return;
        }
        let output = Command::new(engine()).arg(name).output().unwrap();
        print!("{}", String::from_utf8_lossy(&output.stdout));
        assert!(
            output.status.success(),
            "{name}:\n{}",
            String::from_utf8_lossy(&output.stderr)
        );
    }

    #[test]
    fn green_two_vcpu_source_graph_isolation_priority_and_reset() {
        scenario("delivery");
    }

    #[test]
    fn green_lock_graph_door_atomicity_and_inflight_reset() {
        scenario("locks");
    }

    #[test]
    fn green_ipi_graph_order_and_blocked_sipi() {
        scenario("ipi");
    }

    #[test]
    fn green_reflection_class_all_exception_vectors_and_orders() {
        scenario("reflection");
    }

    #[test]
    fn green_capacity_four_and_per_cpu_relatch_surfaces() {
        scenario("capacity");
    }

    #[test]
    fn defect_smp_warm_init_must_discard_only_target_delivery() {
        scenario("init_clear");
    }

    #[test]
    fn defect_smp_vmcs_switch_must_preserve_active_nmi_block() {
        scenario("vmcs_switch");
    }

    #[test]
    fn defect_smp_cr_fold_snapshot_must_include_emulated_write() {
        scenario("cr_snapshot");
    }

    #[test]
    fn green_kernel_boundary_is_host_cpu_and_vmcs_pdptr_are_per_vcpu() {
        let vm = source("kernel/src/vm.rs");
        let run = source("kernel/src/arch/x86_64/vmxrun.rs");
        let cap = source("kernel/src/cap/space.rs");
        assert!(run.contains("VMCS_GUEST_PDPTR0"));
        assert!(run.contains("vmx::ensure_current_vmcs(vmcs)"));
        assert!(run.contains("if cpu != 0"));
        assert!(run.contains("vmcs: &mut vmx::Vmcs"));
        assert!(vm.contains("crate::arch::x86_64::vmxrun::vcpu_run("));
        assert!(vm.contains("vmcs: crate::arch::x86_64::vmx::Vmcs"));
        let reset = function(&cap, "pub(crate) fn vm_reset(");
        assert!(reset.contains("active_vcpu"));
        assert!(reset.contains("VmBusy"));
        assert!(reset.contains("reset_delivery_epoch"));
        let door = function(&cap, "pub(crate) fn vm_inject_interrupt(");
        assert!(
            door.find("for slot in 0..").unwrap() < door.find("let pending_demotable").unwrap()
        );
        assert!(door.contains("let latch = unsafe { &*latch_ptr }.lock()"));
    }

    #[test]
    fn carrier_cold_ap_reaches_named_frontier_without_userspace_claim() {
        let log = source("kernel/logs/ext-smp-ipi/carrier.log");
        let icrs: Vec<_> = log.lines().filter(|l| l.contains("ext-smp icr:")).collect();
        assert_eq!(icrs.len(), 4);
        assert!(icrs[0].contains("mode=5 dest=1") && icrs[0].contains("action=cold-init"));
        assert!(icrs[1].contains("mode=5 dest=1") && icrs[1].contains("action=none"));
        assert!(icrs[2].contains("mode=6 dest=1 vec=0x99 action=sipi-start"));
        assert!(icrs[3].contains("mode=6 dest=1 vec=0x99 action=none"));
        let created: Vec<_> = log
            .lines()
            .filter(|l| l.contains("ext-smp AP created:"))
            .collect();
        assert_eq!(created.len(), 1);
        assert!(created[0].contains("cap=9 apic=1"));
        let exits: Vec<_> = log
            .lines()
            .filter(|l| l.contains("ext-smp AP exit:"))
            .collect();
        assert_eq!(exits.len(), 11);
        assert!(exits.last().unwrap().contains("p0=0x7000"));
        assert!(exits
            .last()
            .unwrap()
            .contains("rip=0x6fff cr0=0x50033 efer=0x901 cs=0x10"));
        let done = log
            .lines()
            .find(|l| l.contains("ext-smp done:"))
            .expect("terminal AP census");
        let fields: std::collections::BTreeMap<_, _> = done
            .split_whitespace()
            .filter_map(|v| v.split_once('='))
            .collect();
        for (key, value) in [
            ("icr", "4"),
            ("init", "1"),
            ("deassert", "1"),
            ("sipi", "2"),
            ("drop", "1"),
            ("vector", "0x99"),
            ("ap-attempts", "11"),
            ("ap-exits", "11"),
            ("ap-failures", "0"),
            ("protected", "1"),
            ("long", "0"),
            ("cpl3", "0"),
            ("bound", "unhandled-AP-EPT"),
        ] {
            assert_eq!(fields.get(key), Some(&value), "carrier census {key}");
        }
        assert_eq!(fields["bsp-attempts"], fields["bsp-exits"]);
        assert!(fields["bsp-attempts"].parse::<u64>().unwrap() > 0);
        assert!(fields["rip-changes"].parse::<u64>().unwrap() > 0);
        assert!(log.contains("[vmm_smoke] exiting; teardown via SYS_PROCESS_EXIT"));
    }

    #[test]
    fn lane_admissions_are_at_end_and_evidence_is_ascii() {
        let ledger = source("TRACK-U-NATIVE-USERLAND.md");
        let last_row = ledger.trim_end().lines().last().unwrap_or("");
        assert!(
            last_row.starts_with("| ext-smp-ipi |") || crate::successor_admits(last_row),
            "TRACK-U last row is {last_row:?}; ours must append or a successor must admit"
        );
        assert_eq!(ledger.matches("| ext-smp-ipi |").count(), 1);
        let lib = source("kernel/tests/r01a-host/src/lib.rs");
        let last_decl = lib
            .lines()
            .rev()
            .find(|l| l.starts_with("pub mod "))
            .unwrap_or("");
        assert!(
            last_decl == "pub mod r_ext_smp_ipi;" || crate::successor_admits(last_decl),
            "last END decl is {last_decl:?}; ours must append or a successor must admit"
        );
        for file in [
            "kernel/logs/ext-smp-ipi/carrier.log",
            "kernel/logs/ext-smp-ipi-audit/two-vcpu.rs",
            "kernel/logs/solo-integration/ext-smp-ipi.cmd.txt",
            "docs/tracku/EXT_SMP_IPI.md",
        ] {
            assert!(source(file).is_ascii(), "{file}");
        }
    }

    const LIFECYCLE: &str = r#"
mod lifecycle {
    use std::sync::{Mutex,MutexGuard};
    pub struct State {pub current_vmcs_phys:Option<u64>,pub vmcs_launched:bool}
    struct Host(Mutex<State>);
    impl Host {fn lock(&self)->MutexGuard<'_,State> {self.0.lock().unwrap()}}
    static BSP_HOST:Host=Host(Mutex::new(State{current_vmcs_phys:None,vmcs_launched:false}));
    pub struct Vmcs(pub u64);
    struct Phys(u64);
    impl Phys {fn as_u64(&self)->u64 {self.0}}
    impl Vmcs {fn phys(&self)->Phys {Phys(self.0)}}
    type VmxError=();
    unsafe fn vmclear_instruction(_:u64)->Result<(),()> {Ok(())}
    unsafe fn vmptrld_instruction(_:u64)->Result<(),()> {Ok(())}
    pub fn set(current:Option<usize>,launched:bool) {let mut s=BSP_HOST.lock();s.current_vmcs_phys=current.map(|v|v as u64);s.vmcs_launched=launched;}
"#;
}
