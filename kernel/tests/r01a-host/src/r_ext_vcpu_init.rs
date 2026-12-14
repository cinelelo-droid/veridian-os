//! Target INIT: replay the live transaction and extend the prior products.

#[cfg(test)]
pub(crate) mod tests {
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

    fn replace(s: &mut String, old: &str, new: &str) {
        assert_eq!(s.matches(old).count(), 1, "extractor anchor {old}");
        *s = s.replace(old, new);
    }

    /// Re-aim (orch4-vcpux): the extracted `init_vcpu_delivery` also authors the
    /// INIT image into the backend door image (902186326 fix(w25-vmx-worldswitch)
    /// F-VWS-6), so the host facade's `VcpuBackendState` can no longer be an empty
    /// tag. Extract the live image types (`VcpuSregImage`, `VmxRegsImage`,
    /// `VcpuXstateImage`, `VcpuReg`, the ABI reg-id consts and
    /// `VM_GUEST_RFLAGS_RESERVED`) from kernel/src verbatim; only the two
    /// hardware-boundary leaves (`VmExitFrame`, `DebugRegs`) and the VMCS page
    /// wrapper (`Vmcs { sregs }`) are host stubs.
    fn backend_image_support() -> String {
        let vm = source("kernel/src/vm.rs");
        let abi = source("kernel/src/syscall/abi.rs");
        let mut out = String::from("mod init_abi {\n");
        for line in abi.lines().filter(|l| {
            l.starts_with("pub const VCPU_REG_") || l.starts_with("pub const VCPU_SREG_")
        }) {
            out.push_str(line);
            out.push('\n');
        }
        out.push_str("}\nmod arch { pub mod x86_64 { pub mod vmx {\n#[derive(Clone,Debug,PartialEq,Eq)] pub struct VmExitFrame { pub rax:u64,pub rbx:u64,pub rcx:u64,pub rdx:u64,pub rsi:u64,pub rdi:u64,pub rbp:u64,pub r8:u64,pub r9:u64,pub r10:u64,pub r11:u64,pub r12:u64,pub r13:u64,pub r14:u64,pub r15:u64 }\nimpl VmExitFrame { pub const fn zeroed()->Self { Self{rax:0,rbx:0,rcx:0,rdx:0,rsi:0,rdi:0,rbp:0,r8:0,r9:0,r10:0,r11:0,r12:0,r13:0,r14:0,r15:0} } }\n#[derive(Clone,Debug,PartialEq,Eq)] pub struct DebugRegs(pub [u64;6]);\nimpl DebugRegs { pub const fn guest_reset()->Self { Self([0;6]) } }\n#[derive(Clone,Debug,PartialEq,Eq)] pub struct Vmcs { pub(crate) sregs: crate::VcpuSregImage }\n} } }\n");
        let konst = |name: &str| {
            let at = vm.find(name).unwrap_or_else(|| panic!("missing {name}"));
            let end = if name.ends_with(')') { at + name.len() + 1 } else { at + vm[at..].find(';').unwrap() + 1 };
            assert!(name.ends_with(')').then(|| &vm[at..end]).map_or(true, |t| t.ends_with(";")));
            format!("{}\n", &vm[at..end])
        };
        for name in [
            "pub const VCPU_REG_IMAGE_LEN",
            "pub const VM_GUEST_RFLAGS_RESERVED",
            "pub const VCPU_SREG_IMAGE_LEN",
            "pub const SREG_AR_DATA",
            "pub const SREG_AR_CODE",
            "pub const SREG_AR_TR_BUSY",
            "pub const SREG_AR_UNUSABLE",
            "pub const SREG_CR0_NE",
            "pub const SREG_CR4_REAL_MODE",
        ] {
            out.push_str(&konst(name));
        }
        out.push_str("#[derive(Debug,Clone,PartialEq,Eq)]\n");
        out.push_str(&konst("pub struct VcpuXstateImage(pub [u64; 64])"));
        out.push_str("#[derive(Debug,Clone,Copy,PartialEq,Eq)]\n#[repr(u64)]\n");
        out.push_str(function(&vm, "pub enum VcpuReg {"));
        for (attr, anchor) in [
            ("", "impl VcpuXstateImage {"),
            ("#[derive(Debug,Clone,PartialEq,Eq)]\n", "pub struct VmxRegsImage {"),
            ("", "impl VmxRegsImage {"),
            ("#[derive(Debug,Clone,PartialEq,Eq)]\n", "pub(crate) struct VmxGuestState {"),
            ("#[derive(Debug,Clone,PartialEq,Eq)]\n", "pub struct VcpuSregImage {"),
            ("", "impl VcpuSregImage {"),
            ("", "pub const fn model_reg_image("),
            ("", "pub const fn model_sreg_image("),
        ] {
            out.push_str(attr);
            out.push_str(function(&vm, anchor));
            out.push('\n');
        }
        out.replace("crate::syscall::", "crate::init_abi::")
    }

    fn extend_prelude(mut code: String) -> String {
        // Re-aim (orch4-vcpux): live backend image instead of the empty-tag facade.
        replace(&mut code, "enum VcpuBackendState { ModelOnly {}, Vmx {} }", "enum VcpuBackendState { ModelOnly { regs:[u64;VCPU_REG_IMAGE_LEN], sregs:VcpuSregImage }, Vmx { vmcs:arch::x86_64::vmx::Vmcs, regs:VmxRegsImage } }");
        replace(&mut code, "if model {VcpuBackendState::ModelOnly{}} else {VcpuBackendState::Vmx{}}", "if model {VcpuBackendState::ModelOnly{regs:model_reg_image(),sregs:model_sreg_image()}} else {VcpuBackendState::Vmx{vmcs:arch::x86_64::vmx::Vmcs{sregs:model_sreg_image()},regs:VmxRegsImage::new()}}");
        code.push_str(&backend_image_support());
        replace(&mut code, "reported_pf_qual:Option<u64>,", "reported_pf_qual:Option<u64>, wait_sipi:bool, init_pending:bool, latch:InitLatch, kick_pending:InitFlag, active:bool, opaque:[u8;32],");
        replace(&mut code, "reported_pf_qual:None }", "reported_pf_qual:None, wait_sipi:false, init_pending:false, latch:InitLatch::new(), kick_pending:InitFlag(false), active:false, opaque:[0xa5;32] }");
        replace(
            &mut code,
            "boot_generation:u64}",
            "boot_generation:u64,vcpu_table:[Option<usize>;16]}",
        );
        replace(
            &mut code,
            "boot_generation:0}",
            "boot_generation:0,vcpu_table:std::array::from_fn(|i|if i<n {Some(i)} else {None})}",
        );
        replace(&mut code, "VmGenerationExhausted}", "VmGenerationExhausted,CapSpace(&'static str),InvalidArgument(&'static str),VcpuNotFound,VcpuNotParked}");
        replace(&mut code, "mod vm {pub(crate) use super::VmObject;", "mod vm {pub(crate) use super::{VmObject,VcpuObject,VcpuRunState,VmResetCensus};pub const MAX_VCPUS_PER_VM:usize=16;");
        replace(&mut code, "fn step(&mut self,cpu:usize,i:u64,f:u64)->Event {", "fn step(&mut self,cpu:usize,i:u64,f:u64)->Event {assert!(!self.cpus[cpu].wait_sipi); self.cpus[cpu].init_pending=false;");
        code
    }

    fn target_support() -> String {
        let vm = source("kernel/src/vm.rs");
        let cap = source("kernel/src/cap/space.rs");
        let run = source("kernel/src/arch/x86_64/vmxrun.rs");
        let clear = function(&vm, "pub fn init_vcpu_delivery(");
        assert!(!clear.contains("self."));
        assert!(!clear.contains("pending_vector"));
        let op = function(&cap, "pub(crate) fn vm_vcpu_init(");
        assert!(op.find("any_thread_active_vcpu_is").unwrap() < op.find(".lock()").unwrap());
        assert!(op.find(".lock()").unwrap() < op.find("init_vcpu_delivery").unwrap());
        let gate = format!("if unsafe {{ {}", function(&vm, "(*vcpu).wait_sipi }"));
        assert!(run.contains(
            "let first_entry = vmcs_clear || !unsafe { (*vcpu).ever_entered } || init_pending;"
        ));
        let image_reset = function(&run, "if init_pending {");
        assert!(image_reset.contains("vmcs.sregs.reset_init_delivery();"));
        format!("{}\nimpl VmObject {{ {clear} }}\nimpl System {{ {op} }}\nfn entry_gate(vcpu:*mut VcpuObject)->Result<(),VmmError> {{ {gate} Ok(()) }}\n", source("kernel/logs/ext-vcpu-init/adapters.rs"))
    }

    fn target_locks(prior: &str) -> String {
        let mut state = function(prior, "struct Locks").to_owned();
        replace(&mut state, "struct Locks", "struct InitLocks");
        replace(
            &mut state,
            "    reset: bool,",
            "    reset: bool,\n    wait: bool,",
        );
        let mut code = function(prior, "fn locks()").to_owned();
        replace(&mut code, "fn locks()", "fn locks_init()");
        replace(
            &mut code,
            "let initial = Locks {",
            "let initial = InitLocks {",
        );
        replace(
            &mut code,
            "        reset: false,",
            "        reset: false,\n        wait: false,",
        );
        replace(
            &mut code,
            "if s.phase == 0 && s.owner[cpu] == 0 {",
            "if s.phase == 0 && s.owner[cpu] == 0 && !(cpu == 1 && s.wait) {",
        );
        replace(&mut code,"        if s.phase == 0 {","        if s.phase == 0 {\n            if s.flight[1] {busy+=1;next.push(s);} else {let mut n=s;n.phase=7;next.push(n);}\n            if s.wait && !s.flight[1] {let mut n=s;n.wait=false;next.push(n);}");
        replace(&mut code,"                _ => {}","                7 if s.owner[1]==0 => {n.owner[1]=3;n.phase=8;next.push(n);}\n                8 => {assert_eq!(s.owner[1],3);assert!(!s.flight[1]);n.payload[1]=4;n.phase=9;assert_eq!(n.payload[0],s.payload[0]);next.push(n);}\n                9 => {assert_eq!(s.owner[1],3);assert!(!s.flight[1]);partial+=1;n.payload[1]=0;n.wait=true;n.phase=10;assert_eq!(n.payload[0],s.payload[0]);next.push(n);}\n                10 => {n.owner[1]=0;n.phase=0;next.push(n);}\n                _ => {}");
        replace(&mut code,"        for n in next {","        for n in next {\n            if s.owner[1]==3 {assert!(!n.flight[1],\"target observer during INIT\");}\n");
        replace(
            &mut code,
            "    assert_eq!((seen.len(), edges, busy, partial), (244, 710, 69, 8));",
            "    assert!(seen.len()>244);assert!(partial>8);",
        );
        replace(&mut code, "lock closure:", "merged INIT lock closure:");
        format!("#[derive(Clone,Copy,Debug,Hash,PartialEq,Eq)]\n{state}\n{code}")
    }

    fn products() -> String {
        let prior = source("kernel/logs/ext-smp-ipi-audit/two-vcpu.rs");
        let mut visit = function(&prior, "fn visit(").to_owned();
        replace(&mut visit, "fn visit(", "fn init_visit(");
        replace(&mut visit, "    if format!(\"{:?}\", s.cpus[0]) > format!(\"{:?}\", s.cpus[1]) {\n        s.cpus.swap(0, 1);\n    }\n", "");
        let mut delivery = function(&prior, "fn delivery()").replace("visit(", "init_visit(");
        replace(&mut delivery, "fn delivery()", "fn delivery_init()");
        replace(&mut delivery, "    while let Some(s) = todo.pop_front() {", "    while let Some(s) = todo.pop_front() {\n        for phase in 0..2 { let mut n=copy(&s); let before=(n.vm.clone(),n.cpus[0].clone()); let result=n.vm_vcpu_init(ObjectHandle{id:0},0,1,phase); assert_eq!((n.vm.clone(),n.cpus[0].clone()),before); if result.is_ok() && phase==0 {assert!(clear(&n.cpus[1])); assert!(n.cpus[1].wait_sipi); assert!(n.cpus[1].init_pending);} else if result.is_err() {assert_eq!(n.cpus,s.cpus);} init_visit(n,&mut seen,&mut todo,&mut pruned); edges+=1;}\n        {let mut n=copy(&s);assert!(n.vm_vcpu_init(ObjectHandle{id:0},0,0,0).is_err());assert_eq!(n.cpus,s.cpus);assert_eq!(n.vm,s.vm);edges+=1;}\n");
        replace(&mut delivery, "        for cpu in 0..2 {\n            let other", "        for cpu in 0..2 {\n            if s.cpus[cpu].wait_sipi {assert!(entry_gate((&s.cpus[cpu] as *const VcpuObject).cast_mut()).is_err());continue;}\n            let other");
        replace(&mut delivery, "            assert!(!n.step(cpu, 0, 0x200).armed());", "            if !n.cpus[cpu].wait_sipi {assert!(!n.step(cpu,0,0x200).armed());} else {assert!(entry_gate(&mut n.cpus[cpu]).is_err());}");
        replace(
            &mut delivery,
            "    assert_eq!((seen.len(), edges, pruned), (8232, 571200, 0));",
            "    assert_eq!(pruned,0); assert!(seen.len()>8232);",
        );
        delivery = delivery.replace("CPU-symmetric two-vCPU", "BSP-distinguished INIT two-vCPU");
        let mut original = function(&prior, "fn init_clear()").to_owned();
        replace(
            &mut original,
            "fn init_clear()",
            "fn fixed_original_init_clear()",
        );
        replace(&mut original,"    println!(\"minimal INIT witness:","    s.vm_vcpu_init(ObjectHandle{id:0},0,1,0).unwrap();ap.init_committed();\n    println!(\"minimal INIT witness:");
        let mut lifecycle = function(&prior, "fn vmcs_switch()").to_owned();
        replace(&mut lifecycle, "fn vmcs_switch()", "fn lifecycle_init()");
        replace(&mut lifecycle, "    while let Some(s) = todo.pop_front() {", "    while let Some(s) = todo.pop_front() {\n        for phase in 0..2 {let mut n=life_copy(&s);if n.s.vm_vcpu_init(ObjectHandle{id:0},0,1,phase).is_ok() {if phase==0 {n.active[1]=false;}life_visit(n,&mut seen,&mut todo);}edges+=1;}\n");
        replace(
            &mut lifecycle,
            "        for cpu in 0..2 {",
            "        for cpu in 0..2 {\n            if s.s.cpus[cpu].wait_sipi {continue;}\n",
        );
        replace(&mut lifecycle, "            let e = n.s.step(cpu, n.block[cpu], 0x200);", "            if n.s.cpus[cpu].init_pending {n.block[cpu]=projected::init_roundtrip(n.block[cpu],false).0;}\n            let e = n.s.step(cpu, n.block[cpu], 0x200);");
        let extended = source("kernel/logs/ext-vmcs-state/lifecycle.rs");
        let mut state = function(&extended, "fn state_graph()").to_owned();
        replace(&mut state, "fn state_graph()", "fn extended_init()");
        replace(&mut state, "    while let Some(s) = todo.pop_front() {", "    while let Some(s) = todo.pop_front() {\n        for phase in 0..2 {let mut n=state_copy(&s);if n.life.s.vm_vcpu_init(ObjectHandle{id:0},0,1,phase).is_ok() {if phase==0 {n.life.active[1]=false;}state_visit(n,&mut seen,&mut todo);}edges+=1;}\n");
        replace(
            &mut state,
            "        for cpu in 0..2 {",
            "        for cpu in 0..2 {\n            if s.life.s.cpus[cpu].wait_sipi {continue;}\n",
        );
        replace(&mut state, "                let o = n.life.s.step(cpu, n.life.block[cpu], 0x200);", "                if n.life.s.cpus[cpu].init_pending {let r=projected::init_roundtrip(n.life.block[cpu],n.paging[cpu]);n.life.block[cpu]=r.0;n.paging[cpu]=r.1;}\n                let o = n.life.s.step(cpu, n.life.block[cpu], 0x200);");
        format!(
            "{visit}\n{delivery}\n{original}\n{lifecycle}\n{state}\n{}\n{}",
            target_locks(&prior),
            source("kernel/logs/ext-vcpu-init/products.rs")
        )
    }

    fn engine() -> &'static PathBuf {
        static ENGINE: OnceLock<PathBuf> = OnceLock::new();
        ENGINE.get_or_init(|| {
            let prior = source("kernel/tests/r01a-host/src/r_ext_smp_ipi.rs");
            let support = &prior[prior.find("    fn root()").unwrap()..prior.find("    fn scenario(").unwrap()];
            let lifecycle = prior.split_once("const LIFECYCLE: &str = r#\"").unwrap().1.split_once("\"#;").unwrap().0;
            let image = source("kernel/tests/r01a-host/src/r_ext_vmcs_state.rs");
            let mut projection = image[image.find("    fn projection()").unwrap()..image.find("    fn engine()").unwrap()].to_owned();
            replace(&mut projection, "p.push_str(&source(\"kernel/logs/ext-vmcs-state/register-roundtrip.rs\"));", "p.push_str(&source(\"kernel/logs/ext-vmcs-state/register-roundtrip.rs\")); p.push_str(&source(\"kernel/logs/ext-vcpu-init/init-roundtrip.rs\"));");
            let ours = source("kernel/tests/r01a-host/src/r_ext_vcpu_init.rs");
            let extensions = &ours[ours.find("    fn replace(").unwrap()..ours.find("    fn engine()").unwrap()];
            let mut support = support.to_owned();
            replace(&mut support, "let mut code = prelude.split_once(\"\\\"#;\").unwrap().0.to_owned();", "let mut code = extend_prelude(prelude.split_once(\"\\\"#;\").unwrap().0.to_owned());");
            replace(&mut support, "code.push_str(&source(\"kernel/logs/ext-smp-ipi-audit/two-vcpu.rs\"));", "code.push_str(&source(\"kernel/logs/ext-smp-ipi-audit/two-vcpu.rs\").replace(\"fn main()\",\"fn prior_main()\")); code.push_str(&target_support()); code.push_str(&projection().replace(\"fn main()\",\"fn prior_image_main()\")); code.push_str(&products());");
            replace(&mut support, "target/ext-smp-ipi-host", "target/ext-vcpu-init-host");
            let dir = root().join("target/ext-vcpu-init-driver");
            fs::create_dir_all(&dir).unwrap();
            let driver = format!("use std::{{fs,path::PathBuf,process::Command,sync::OnceLock}};\nconst LIFECYCLE:&str={lifecycle:?};\n{support}\n{projection}\n{extensions}\nfn main(){{println!(\"{{}}\",engine().display());}}\n");
            fs::write(dir.join("driver.rs"), driver).unwrap();
            let build = Command::new("rustc").args(["--edition=2021", "-Awarnings"])
                .env("CARGO_MANIFEST_DIR",root().join("kernel/tests/r01a-host"))
                .arg(dir.join("driver.rs")).arg("-o").arg(dir.join("driver")).output().unwrap();
            assert!(build.status.success(),"{}",String::from_utf8_lossy(&build.stderr));
            let built = Command::new(dir.join("driver")).output().unwrap();
            assert!(built.status.success(),"{}",String::from_utf8_lossy(&built.stderr));
            PathBuf::from(String::from_utf8(built.stdout).unwrap().trim())
        })
    }

    pub(crate) fn scenario(name: &str) -> String {
        let output = Command::new(engine()).arg(name).output().unwrap();
        let text = String::from_utf8(output.stdout).unwrap();
        print!("{text}");
        assert!(
            output.status.success(),
            "{name}: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        text
    }

    #[test]
    fn target_delivery_product() {
        // Re-aim (orch4-vcpux): 10268 -> 18500 states. Base closure grew 4178 -> 8232
        // (4d45dd1ae F-IRQ-7 per-destination door state) and INIT now also authors the
        // backend door image (902186326 F-VWS-6), which the host facade carries live.
        assert!(scenario("delivery_init").contains("delivery closure: 18500 BSP-distinguished INIT two-vCPU states; 1322772 attempted transitions"));
    }
    #[test]
    fn target_lock_projection() {
        let out = scenario("locks_init");
        assert!(out.contains("merged INIT lock closure: 513 states; 1373 transitions"));
        assert!(out.contains("target lock closure: 105 states; 170 transitions"));
    }
    #[test]
    fn target_lifecycle_closure() {
        // Re-aim (orch4-vcpux): 613/3404 -> 961/5489, same causes (4d45dd1ae, 902186326).
        assert!(scenario("lifecycle_init").contains("961 states; 5489 transitions"));
    }
    #[test]
    fn target_extended_vmcs_closure() {
        // Re-aim (orch4-vcpux): 2278/19532 -> 3662/32496, same causes (4d45dd1ae, 902186326).
        assert!(scenario("extended_init").contains("3662 states; 32496 transitions"));
    }
    #[test]
    fn defect_smp_warm_init_must_discard_only_target_delivery() {
        let out = scenario("init_fixed");
        assert!(out.contains("warm INIT fixed witness: 512 cases"));
        assert!(out.contains("action=SelectiveResetDecision"));
    }
    #[test]
    fn live_guard_matrix_refusals_and_three_target_isolation() {
        assert!(scenario("guards").contains("INIT guards: 24576 cases"));
    }
    #[test]
    fn regression_products() {
        let mut out = String::new();
        for name in [
            // Re-aim (orch4-vcpux): 4178/289896 -> 8232/571200 (4d45dd1ae).
            "delivery",
            "locks",
            "ipi",
            "reflection",
            "capacity",
            "vmcs_switch",
            "state",
            "registers",
        ] {
            out.push_str(&scenario(name));
        }
        for count in [
            "8232", "571200", "244", "710", "4032", "256", "2040", "354", "1408", "1394", "10261",
            "72",
        ] {
            assert!(out.contains(count), "regression output missing {count}");
        }
        for rel in [
            "docs/tracku/EXT_VCPU_INIT.md",
            "docs/ring0/VM_VCPU_INIT_CONTRACT.md",
            "kernel/logs/ext-vcpu-init/adapters.rs",
            "kernel/logs/ext-vcpu-init/products.rs",
            "kernel/logs/ext-vcpu-init/formal-products.log",
            "kernel/logs/ext-vcpu-init/carrier.log",
            "kernel/logs/solo-integration/ext-vcpu-init.cmd.txt",
        ] {
            assert!(
                fs::read(root().join(rel)).unwrap().is_ascii(),
                "non-ASCII evidence: {rel}"
            );
        }
    }
}
