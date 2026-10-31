//! Lane `w19-vm-reset-op`: the `SYS_VM_RESET` transaction --
//! the F-DA-6 closure (kernel/logs/ext-reset-correctness/
//! RESET-EPOCH-PROOF.md, architect-approved option A). The op
//! atomically discards every prior-epoch interrupt-delivery
//! occupant under an all-parked guard and advances the Vm's
//! nonwrapping `boot_generation`; the VMM commits its model
//! rebuild + `author_vcpu_entry` only after the op succeeds.
//!
//! Pins here bind every contract clause:
//!
//! - cap/right/CDT gate + the all-parked guard order +
//!   `VmBusy` refusal before any mutation (source pins on the
//!   `cap::space::vm_reset` door body),
//! - the documented lock order `CAP_SPACE -> vCPU latch ->
//!   VMX_RUN_GATE` and the feature-gated backend clear,
//! - generation nonwrap + first-fallible-step-before-any-write
//!   ordering (source pins on `reset_delivery_epoch`),
//! - the typed refusal classes (`VmBusy` -> INVALID,
//!   `VmGenerationExhausted` -> DENIED),
//! - the RAX=0 / RDX=generation dispatch out-convention,
//! - row 93 in both ABI sources + the regenerated manifest,
//! - the leg's op-gated commit (`vm_reset` before
//!   `author_vcpu_entry`, Busy defers, other refusals drop),
//! - and a compiled host slice that runs the EXTRACTED
//!   production `reset_delivery_epoch` body against the
//!   all-or-nothing / per-surface-census / generation clauses
//!   on a two-vCPU image.
//!
//! Expected-red flips this lane owns in sibling bookkeeping:
//! `r_ext_reset_correctness::current_reset_commit_has_no_
//! kernel_reset_operation` (the "no reset op exists" witness --
//! the op now exists) and `reset_projection_preserves_the_
//! existing_graph_invariants` (its injected candidate-edge count
//! predates the real reset transition). Integrator-owned re-aim.

#[cfg(test)]
mod tests {
    use crate::source_pins::{read_anchor, repo_root};
    use crate::successor_admits;
    use std::fs;
    use std::process::Command;

    const SPACE_RS: &str = "kernel/src/cap/space.rs";
    const VM_RS: &str = "kernel/src/vm.rs";
    const VMXRUN_RS: &str = "kernel/src/arch/x86_64/vmxrun.rs";
    const MOD_RS: &str = "kernel/src/syscall/mod.rs";
    const KABI_RS: &str = "kernel/src/syscall/abi.rs";
    const SHARED_ABI_RS: &str = "shared/src/syscall_abi.rs";
    const LIBVERIDIAN_RS: &str = "libveridian/src/syscalls.rs";
    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const AUDIT_RS: &str = "kernel/tests/r01a-host/src/r_deep_interrupt_audit.rs";
    const LANE_DOC: &str = "docs/tracku/W19_VM_RESET_OP.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/w19-vm-reset-op.cmd.txt";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";
    const MANIFEST: &str = "conformance/abi-freeze-1.0.manifest.txt";
    const BOUNDARY_DOC: &str = "docs/ring0/ABI-FREEZE-1.0.md";

    /// Brace-balanced extraction, same contract as the deep-audit
    /// file's `function`: from `name` through the closing `}`.
    fn function<'a>(text: &'a str, name: &str) -> &'a str {
        let start = text.find(name).unwrap_or_else(|| panic!("missing {name}"));
        let body = start + text[start..].find('{').unwrap();
        let mut depth = 0;
        for (offset, ch) in text[body..].char_indices() {
            match ch {
                '{' => depth += 1,
                '}' => {
                    depth -= 1;
                    if depth == 0 {
                        return &text[start..body + offset + 1];
                    }
                }
                _ => {}
            }
        }
        panic!("unclosed {name}")
    }

    /// Whitespace-free copy for order pins.
    fn flat(src: &str) -> String {
        src.chars().filter(|c| !c.is_whitespace()).collect()
    }

    fn ordered(body: &str, needles: &[&str]) {
        let compact = flat(body);
        let mut at = 0usize;
        for needle in needles {
            let folded: String = needle.chars().filter(|c| !c.is_whitespace()).collect();
            let found = compact[at..]
                .find(&folded)
                .unwrap_or_else(|| panic!("missing `{needle}` after offset {at}"));
            at += found + folded.len();
        }
    }

    /// Clause 1/2/3: the door's cap gate, all-parked guard, latch
    /// order, and Busy refusal all precede the first mutation.
    #[test]
    fn door_gate_guard_and_lock_order() {
        let space = read_anchor(SPACE_RS);
        let door = function(&space, "pub(crate) fn vm_reset(");
        ordered(
            door,
            &[
                "slot_matches_handle(CapType::CNode, root_cnode)",
                "lookup_slot_cap(root_cnode_id, vm_cptr)",
                "has_right(CapRights::WRITE)",
                "require_valid_cdt(&vm_cap)",
                "any_thread_active_vcpu_is(vcpu_id)",
                "addr_of!((*vcpu_ptr).latch)",
                "latch.dying",
                "VcpuRunState::Parked",
                "kick_pending",
                "reset_delivery_epoch(&mut vcpu_ptrs)",
            ],
        );
        // Every Busy refusal returns BEFORE the transaction core --
        // the all-or-nothing window.
        let mut busy = 0usize;
        for (idx, _) in door.match_indices("VmmError::VmBusy") {
            busy += 1;
            assert!(
                idx < door.find("reset_delivery_epoch").unwrap(),
                "VmBusy refusal appears after the mutation window"
            );
        }
        assert!(
            busy >= 3,
            "entered/dying/kick/active guards each name VmBusy"
        );
        // Lock order is documented verbatim in the door comment
        // (above the fn signature -- outside the extracted body).
        assert!(space.contains("CAP_SPACE -> vCPU latch"));
        assert!(space.contains("VMX_RUN_GATE"));
    }

    /// Clause 5 (backend half): the door clears the backend
    /// entry-event/window surface per backend, non-fatally.
    #[test]
    fn door_backend_clear_is_gated_and_nonfatal() {
        let space = read_anchor(SPACE_RS);
        let door = function(&space, "pub(crate) fn vm_reset(");
        let vmx = door.find("hypervisor-vmx").unwrap();
        assert!(vmx > door.find("reset_delivery_epoch").unwrap());
        assert!(door.contains("reset_entry_surface(vmcs)"));
        assert!(door.contains("read_int_control"));
        assert!(door.contains("set_int_vector(0)"));
        assert!(door.contains("set_int_control(0)"));
        assert!(door.contains("backend_errors += 1"));
        // The census print names every surface + the generation.
        for cell in [
            "gen={}",
            "total={}",
            "pend={}",
            "head={}",
            "code={}",
            "tail={}",
            "age={}",
            "exc={}",
            "pfq={}",
            "hlt={}",
            "backend={}",
            "berr={}",
        ] {
            assert!(door.contains(cell), "census print missing {cell}");
        }
    }

    /// Clauses 4/5: the extracted transaction core -- the generation
    /// check is the first fallible step; every write after it is
    /// infallible; the generation commit is the last write.
    #[test]
    fn transaction_core_generation_first_and_total() {
        let vm = read_anchor(VM_RS);
        let core = function(&vm, "pub fn reset_delivery_epoch(");
        ordered(
            core,
            &[
                "boot_generation",
                "checked_add(1)",
                "VmGenerationExhausted",
                "pending_vector.take()",
                "staged_inject.take()",
                "staged_inject_code.take()",
                "staged_inject_tail.clear()",
                "staged_inject_age = 0",
                "reported_exception.take()",
                "reported_pf_qual.take()",
                "last_exit_hlt = false",
                "self.boot_generation = next",
                "Ok((next, census))",
            ],
        );
        assert!(read_anchor(VM_RS).contains("pub boot_generation: u64"));
        assert!(read_anchor(VM_RS).contains("pub struct VmResetCensus"));
    }

    /// Error mapping: VmBusy -> SYS_ERR_VM_INVALID (a state refusal,
    /// same class as VcpuNotParked/InjectOccupied);
    /// VmGenerationExhausted -> SYS_ERR_VM_DENIED (terminal).
    #[test]
    fn typed_refusal_classes() {
        let vm = read_anchor(VM_RS);
        let compact = flat(&vm);
        assert!(compact.contains("Self::VmBusy=>syscall::SYS_ERR_VM_INVALID"));
        assert!(compact.contains("Self::VmGenerationExhausted=>syscall::SYS_ERR_VM_DENIED"));
        assert!(vm.contains("vm reset refused: a vcpu is not parked"));
        assert!(vm.contains("vm boot generation exhausted"));
    }

    /// The VMX backend clear serializes on the run gate and touches
    /// exactly the armed entry surface (0x4016 / 0x4018 / 0x4002.2).
    #[test]
    fn vmx_backend_surface_clear() {
        let run = read_anchor(VMXRUN_RS);
        let clear = function(&run, "pub(crate) fn reset_entry_surface(");
        ordered(
            clear,
            &[
                "VMX_RUN_GATE.lock()",
                "ensure_current_vmcs",
                "vmread_field(0x4016)",
                "vmwrite_field(0x4016, 0)",
                "vmwrite_field(0x4018, 0)",
                "vmread_field(0x4002)",
                "& !0b100u64",
            ],
        );
        // Sibling pin: the entry arm still rewrites all three fields
        // unconditionally -- residue is provably dead.
        let run_gate_lock = run.find("let _run_gate = VMX_RUN_GATE.lock()").unwrap();
        let intr = run.find("vmwrite_field(0x4016, intr_info)").unwrap();
        assert!(run_gate_lock < intr);
    }

    /// Row 93 in both ABI sources, the dispatch arm, the libveridian
    /// wrapper's RDX out-convention, and the regenerated manifest.
    #[test]
    fn abi_row_dispatch_and_manifest() {
        assert!(read_anchor(KABI_RS).contains("pub const SYS_VM_RESET: u64 = 93;"));
        let shared = read_anchor(SHARED_ABI_RS);
        assert!(shared.contains("pub const SYS_VM_RESET: u64 = 93;"));
        assert!(shared.contains("| `SYS_VM_RESET` | vm_cptr"));
        assert!(shared.contains("RDX=generation"));

        let mod_rs = read_anchor(MOD_RS);
        let disp = function(&mod_rs, "abi::SYS_VM_RESET =>");
        ordered(
            disp,
            &[
                "current_cspace_root()",
                "space.vm_reset(caller_root, frame.rdi)",
                "frame.rdx = generation",
                "as_return_code()",
            ],
        );

        let lib_rs = read_anchor(LIBVERIDIAN_RS);
        let lib = function(&lib_rs, "pub fn vm_reset(");
        ordered(
            lib,
            &[
                "inout(\"rax\") SYS_VM_RESET => ret",
                "in(\"rdi\") vm_cptr",
                "lateout(\"rdx\") generation",
                "if ret == 0 { Ok(generation) }",
            ],
        );

        let manifest = read_anchor(MANIFEST);
        assert_eq!(manifest.matches("SYS_VM_RESET: u64 = 93").count(), 2);
        assert!(manifest.contains("arm SYS_VM_RESET"));
        assert!(manifest.contains("body SYS_VM_RESET sha256:"));
        assert!(manifest.contains("SYS_VM_RESET 93 adjoined"));
    }

    /// The leg's commit path is op-gated: `vm_reset` precedes the
    /// model rebuild + `author_vcpu_entry`; Busy defers; any other
    /// typed refusal drops the request uncommitted.
    #[test]
    fn leg_commit_is_op_gated() {
        let leg = read_anchor(LEG_RS);
        let commit = function(&leg, "if w17r_pending {");
        ordered(
            commit,
            &[
                "if w15_inj_in_flight",
                "w17r_defer += 1",
                "vm_reset(vm_cptr)",
                "Err(e) if e == SYS_ERR_VM_INVALID",
                "w17r_refused += 1",
                "Ok(generation)",
                "author_vcpu_entry(vcpu_cptr)",
                "w17r_pending = false",
            ],
        );
        // The defer window survives verbatim (the green contract pin
        // reads these two strings).
        assert!(leg.contains("if w15_inj_in_flight"));
        assert!(leg.contains("w15_inj_in_flight = false;"));
        // The census line carries the op's outcome.
        let census = &leg[leg.find("w17r done:").unwrap()..];
        for cell in ["commit=", "defer=", "refused=", "gen=", "pending="] {
            assert!(census.contains(cell), "w17r census missing {cell}");
        }
    }

    /// The audit re-aim is source-bound: the extraction list names
    /// the production method, the graph carries the real reset
    /// edge, and the scenario keeps the ext pin's anchors.
    #[test]
    fn audit_reaim_is_source_bound() {
        let audit = read_anchor(AUDIT_RS);
        assert!(audit.contains("\"pub fn reset_delivery_epoch(\""));
        let scenario = function(&audit, "\"reset_epoch\"=> {");
        assert!(scenario.contains("assert_eq!(&*s.cpus[0].staged_inject_tail,&[(48,None)])"));
        assert!(scenario.contains("s.reset().unwrap()"));
        assert!(scenario.contains("assert!(s.cpus[0].staged_inject_tail.is_empty()"));
        assert!(scenario.contains("VmGenerationExhausted"));
        assert!(scenario.contains("RESET_PRESERVES_DELIVERY"));
        // The NMI witness: armed NMI, re-latch, reset, no delivery.
        ordered(
            scenario,
            &[
                "n.door(2).unwrap()",
                "Some(2)",
                "n.door(2).unwrap()",
                "n.reset().unwrap()",
                "assert!(!n.step(0,0,0).armed()",
            ],
        );
        // The graph edge is the real transition, not a candidate.
        assert!(audit.contains("if n.reset().is_ok() {visit(n,&mut seen,&mut todo);}"));
        assert!(audit.contains("s.vm.boot_generation=0;"));
        assert!(audit.contains("844212+seen.len()"));
    }

    /// Compiled host slice: the EXTRACTED production
    /// `reset_delivery_epoch` body (byte-for-byte via `function`)
    /// runs the contract clauses on a two-vCPU image -- per-surface
    /// census counts, generation bump, all-or-nothing on the
    /// second vCPU, nonwrap refusal with no mutation, and a clean
    /// second reset.
    #[test]
    fn extracted_core_holds_the_contract() {
        let vm = read_anchor(VM_RS);
        let core = function(&vm, "pub fn reset_delivery_epoch(");
        let census_decl = function(&vm, "pub struct VmResetCensus");
        let code = format!(
            r#"
#![allow(dead_code, unused_variables)]
mod heapless {{
    #[derive(Clone, Debug, PartialEq, Eq)]
    pub struct Vec<T,const N:usize>(std::vec::Vec<T>);
    impl<T,const N:usize> Vec<T,N> {{
        pub fn new() -> Self {{ Self(std::vec::Vec::new()) }}
        pub fn push(&mut self,v:T) -> Result<(),T> {{ if self.0.len()==N {{Err(v)}} else {{self.0.push(v);Ok(())}} }}
        pub fn clear(&mut self) {{ self.0.clear() }}
    }}
    impl<T,const N:usize> std::ops::Deref for Vec<T,N> {{ type Target=[T]; fn deref(&self)->&[T] {{&self.0}} }}
}}
#[derive(Clone,Debug,PartialEq,Eq)]
enum VcpuBackendState {{ ModelOnly {{}} }}
#[derive(Clone,Debug,PartialEq,Eq)]
struct VcpuObject {{
    backend_state:VcpuBackendState,
    staged_inject:Option<u8>, staged_inject_code:Option<u32>, staged_inject_age:u32,
    staged_inject_tail:heapless::Vec<(u8,Option<u32>),4>,
    reported_exception:Option<(u8,Option<u32>)>, last_exit_hlt:bool,
    reported_pf_qual:Option<u64>,
}}
#[derive(Clone,Debug,PartialEq,Eq)]
struct Irq {{ pending_vector:Option<u8> }}
#[derive(Clone,Debug,PartialEq,Eq)]
struct VmObject {{irq_injection:Irq, boot_generation:u64}}
#[derive(Debug,PartialEq,Eq)]
enum VmmError {{VmBusy, VmGenerationExhausted}}
#[derive(Debug, Default, Clone, Copy)]
{census_decl}
impl VmObject {{
{core}
}}
fn seeded(cpu:u8) -> VcpuObject {{
    let mut tail=heapless::Vec::new();
    tail.push((48,None)).ok().unwrap(); tail.push((49,Some(1))).ok().unwrap();
    VcpuObject {{ backend_state:VcpuBackendState::ModelOnly{{}},
        staged_inject:Some(49+cpu), staged_inject_code:Some(3), staged_inject_age:31,
        staged_inject_tail:tail, reported_exception:Some((14,Some(5))),
        last_exit_hlt:true, reported_pf_qual:Some(0xdead+cpu as u64) }}
}}
fn main() {{
    // All-or-nothing across a SECOND vCPU + per-surface census.
    let mut vm=VmObject{{irq_injection:Irq{{pending_vector:Some(50)}},boot_generation:7}};
    let mut c0=seeded(0); let mut c1=seeded(1);
    let mut ptrs=vec![&mut c0 as *mut VcpuObject, &mut c1 as *mut VcpuObject];
    let (gen,census)=vm.reset_delivery_epoch(ptrs.as_mut_slice()).unwrap();
    assert_eq!(gen,8);
    assert_eq!(vm.boot_generation,8);
    assert!(vm.irq_injection.pending_vector.is_none());
    for c in [&c0,&c1] {{
        assert!(c.staged_inject.is_none()&&c.staged_inject_code.is_none());
        assert!(c.staged_inject_tail.is_empty()&&c.staged_inject_age==0);
        assert!(c.reported_exception.is_none()&&c.reported_pf_qual.is_none());
        assert!(!c.last_exit_hlt);
    }}
    assert_eq!((census.pending_vector,census.staged_head,census.staged_code,
                census.tail_elems,census.aged_heads,census.exceptions,
                census.pf_quals,census.hlt_marks),
               (1,2,2,4,2,2,2,2));
    // Nonwrap refusal: generation exhausted -> no mutation.
    vm.boot_generation=u64::MAX;
    vm.irq_injection.pending_vector=Some(51);
    let before=vm.clone();
    assert_eq!(vm.reset_delivery_epoch(&mut[]).map(|(g,_)|g),
               Err(VmmError::VmGenerationExhausted));
    assert_eq!(vm,before);
    // A cleared VM resets cleanly again; the census is honest zeros.
    vm.boot_generation=8;
    let (gen,c2)=vm.reset_delivery_epoch(&mut[]).unwrap();
    assert_eq!(gen,9);
    assert_eq!((c2.pending_vector,c2.staged_head,c2.tail_elems),(1,0,0));
    println!("w19 extracted core: 2-vcpu census + generation + nonwrap + second-reset green");
}}
"#,
            census_decl = census_decl,
            core = core,
        );
        let dir = repo_root().join("target/w19-vm-reset-op");
        fs::create_dir_all(&dir).unwrap();
        let input = dir.join("reset_core.rs");
        let output = dir.join("reset_core");
        fs::write(&input, code).unwrap();
        let build = Command::new("rustc")
            .args(["--edition=2021", "-O"])
            .arg(&input)
            .arg("-o")
            .arg(&output)
            .output()
            .unwrap();
        assert!(
            build.status.success(),
            "{}",
            String::from_utf8_lossy(&build.stderr)
        );
        let run = Command::new(output).output().unwrap();
        assert!(
            run.status.success(),
            "{}\n{}",
            String::from_utf8_lossy(&run.stdout),
            String::from_utf8_lossy(&run.stderr)
        );
        print!("{}", String::from_utf8_lossy(&run.stdout));
    }

    /// Boundary-doc census: the new row is admitted under the
    /// section-13 amendment record and the doc's census cells
    /// count it.
    #[test]
    fn boundary_doc_records_row_93() {
        let doc = read_anchor(BOUNDARY_DOC);
        assert!(doc.contains("`SYS_VM_RESET`"));
        assert!(doc.contains("| w19-vm-reset-op ("));
        // The row lands inside the boundary doc's census window
        // (served-row list, arm count, dispatch floor, lineage).
        assert!(doc.contains("**93** `SYS_VM_RESET` (w19-vm-reset-op)"));
        assert!(doc.contains("94 dispatch arm-pattern members"));
        assert!(doc.contains("104 `pub const SYS_*` names over 92"));
    }

    /// Lane bookkeeping: MODS/ROWS/END admits, TRACK-U row,
    /// .gitignore negation, lane doc + sidecar present and ASCII.
    #[test]
    fn lane_bookkeeping_admitted_and_ascii() {
        let lib = read_anchor(LIB);
        assert!(lib.contains("\"r_w19_vm_reset_op\""));
        assert!(lib.contains("\"| w19-vm-reset-op |\""));
        assert!(lib.contains("pub mod r_w19_vm_reset_op;"));
        assert!(successor_admits("pub mod r_w19_vm_reset_op;"));
        assert!(successor_admits("| w19-vm-reset-op |"));
        assert!(read_anchor(TRACKER).contains("| w19-vm-reset-op |"));
        assert!(
            read_anchor(GITIGNORE).contains("!kernel/logs/w19-vm-reset-op/**/*.log"),
            "gitignore negation missing"
        );
        let doc = read_anchor(LANE_DOC);
        for needle in ["SYS_VM_RESET", "F-DA-6", "boot_generation", "93"] {
            assert!(doc.contains(needle), "lane doc missing {needle}");
        }
        for path in [
            LANE_DOC,
            SIDECAR,
            "kernel/tests/r01a-host/src/r_w19_vm_reset_op.rs",
        ] {
            assert!(read_anchor(path).is_ascii(), "non-ASCII: {path}");
        }
    }
}
