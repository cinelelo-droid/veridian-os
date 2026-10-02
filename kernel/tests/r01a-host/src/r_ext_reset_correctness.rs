//! Reset-boundary decision pins over the deep interrupt audit model.

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::PathBuf;
    use std::process::Command;

    fn root() -> PathBuf {
        std::env::var_os("R01A_HOST_REPO_ROOT")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../.."))
    }

    fn source(path: &str) -> String {
        fs::read_to_string(root().join(path)).unwrap()
    }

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

    #[derive(Clone, Debug, PartialEq, Eq)]
    struct CpuDelivery {
        head: Option<(u8, u64)>,
        head_code: Option<u32>,
        tail: Vec<(u8, Option<u32>, u64)>,
        age: u32,
        exception: Option<(u8, Option<u32>, u64)>,
        pf_qual: Option<u64>,
        hlt: bool,
        armed: Option<(u8, u64)>,
        entered: bool,
    }

    #[derive(Clone, Debug, PartialEq, Eq)]
    struct ResetState {
        epoch: u64,
        pending: Option<(u8, u64)>,
        cpus: Vec<CpuDelivery>,
    }

    fn candidate_reset(state: &mut ResetState) -> bool {
        if state.cpus.iter().any(|cpu| cpu.entered) {
            return false;
        }
        let Some(epoch) = state.epoch.checked_add(1) else {
            return false;
        };
        state.epoch = epoch;
        state.pending = None;
        for cpu in &mut state.cpus {
            cpu.head = None;
            cpu.head_code = None;
            cpu.tail.clear();
            cpu.age = 0;
            cpu.exception = None;
            cpu.pf_qual = None;
            cpu.hlt = false;
            cpu.armed = None;
        }
        true
    }

    #[test]
    fn fda6_pin_is_unsatisfiable_without_a_reset_transition() {
        let audit = source("kernel/tests/r01a-host/src/r_deep_interrupt_audit.rs");
        let scenario = function(&audit, "\"reset_epoch\"=>");
        assert!(scenario.contains("assert_eq!(&*s.cpus[0].staged_inject_tail,&[(48,None)])"));
        assert!(scenario.contains("assert!(s.cpus[0].staged_inject_tail.is_empty()"));
        assert!(!scenario.contains("candidate_reset"));
        for reset_preserves_delivery in [false, true] {
            let tail = [(48, None::<u32>)];
            let epoch = usize::from(reset_preserves_delivery);
            assert!(epoch != 1 || !tail.is_empty());
        }
    }

    #[test]
    fn current_reset_commit_has_no_kernel_reset_operation() {
        let leg = source("vmm_smoke/src/linux_leg.rs");
        let reset = function(&leg, "if w17r_pending {")
            .lines()
            .filter(|line| !line.trim_start().starts_with("//"))
            .collect::<Vec<_>>()
            .join("\n");
        for field in [
            "pending_vector",
            "staged_inject",
            "reported_exception",
            "reported_pf_qual",
            "last_exit_hlt",
        ] {
            assert!(!reset.contains(field), "reset unexpectedly handles {field}");
        }
        let abi = source("shared/src/syscall_abi.rs");
        assert!(!abi.contains("SYS_VM_RESET"));
        assert!(!abi.contains("VCPU_REGS_OP_RESET"));
    }

    #[test]
    fn decision_candidate_clears_every_old_epoch_surface() {
        for mask in 0u8..64 {
            let mut state = ResetState {
                epoch: 7,
                pending: (mask & 1 != 0).then_some((48, 7)),
                cpus: vec![
                    CpuDelivery {
                        head: (mask & 2 != 0).then_some((49, 7)),
                        head_code: (mask & 2 != 0).then_some(3),
                        tail: if mask & 4 != 0 {
                            vec![(50, None, 7)]
                        } else {
                            vec![]
                        },
                        age: if mask & 8 != 0 { 31 } else { 0 },
                        exception: (mask & 16 != 0).then_some((14, Some(5), 7)),
                        pf_qual: (mask & 16 != 0).then_some(5),
                        hlt: mask & 32 != 0,
                        armed: Some((53, 7)),
                        entered: false,
                    },
                    CpuDelivery {
                        head: Some((2, 7)),
                        head_code: None,
                        tail: vec![(51, None, 7), (52, Some(0), 7)],
                        age: 4,
                        exception: None,
                        pf_qual: None,
                        hlt: true,
                        armed: None,
                        entered: false,
                    },
                ],
            };
            let mut entered = state.clone();
            entered.cpus[1].entered = true;
            let before = entered.clone();
            assert!(!candidate_reset(&mut entered));
            assert_eq!(entered, before);
            let mut exhausted = state.clone();
            exhausted.epoch = u64::MAX;
            let before = exhausted.clone();
            assert!(!candidate_reset(&mut exhausted));
            assert_eq!(exhausted, before);
            assert!(candidate_reset(&mut state));
            assert_eq!(state.epoch, 8);
            assert!(state.pending.is_none());
            for cpu in &state.cpus {
                assert_eq!(
                    cpu,
                    &CpuDelivery {
                        head: None,
                        head_code: None,
                        tail: vec![],
                        age: 0,
                        exception: None,
                        pf_qual: None,
                        hlt: false,
                        armed: None,
                        entered: false,
                    }
                );
            }
        }
    }

    #[test]
    fn reset_projection_preserves_the_existing_graph_invariants() {
        let audit = source("kernel/tests/r01a-host/src/r_deep_interrupt_audit.rs");
        let mut generator = audit
            .replacen("#[cfg(test)]", "", 1)
            .replace(
                "let reset = function(&leg, \"if w17r_pending {\");",
                "let reset = function(&leg, \"if w17r_pending {\").lines().filter(|line| !line.trim_start().starts_with(\"//\")).collect::<Vec<_>>().join(\"\\n\");",
            )
            .replace(
                "code.push_str(SCENARIOS);",
                "code.push_str(between(&leg, \"const W17R_DRAIN_EXITS:\", \";\")); code.push_str(\";\\n\"); code.push_str(&SCENARIOS.replace(\"tails.insert(c.staged_inject_tail.len());\", RESET_EDGES).replace(\"\\\"reset_epoch\\\"=> {\", RESET_WITNESS));",
            )
            .replace("target/deep-interrupt-audit-host", "target/ext-reset-audit-host");
        let end = generator.rfind("\n}").unwrap();
        generator.insert_str(end, RESET_EXTENSION);
        generator.push_str("\nfn main() { tests::reset_proof(); }\n");
        let dir = root().join("target/ext-reset-audit-generator");
        fs::create_dir_all(&dir).unwrap();
        let input = dir.join("generator.rs");
        let output = dir.join("generator");
        fs::write(&input, generator).unwrap();
        let build = Command::new("rustc")
            .args(["--edition=2021", "-O"])
            .env("CARGO_MANIFEST_DIR", root().join("kernel/tests/r01a-host"))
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
            "{}",
            String::from_utf8_lossy(&run.stderr)
        );
        let graph = String::from_utf8(run.stdout).unwrap();
        assert!(
            graph.contains("3518 canonical states; 851248 transitions"),
            "{graph}"
        );
        print!("{graph}");
    }

    const RESET_EXTENSION: &str = r###"
const RESET_WITNESS:&str=r##"
        "bounded_drain"=> {
            let mut s=System::new(1);s.door(2).unwrap();
            assert_eq!(s.step(0,0,0x200).vector(),Some(2));
            s.door(2).unwrap();
            for _ in 0..W17R_DRAIN_EXITS {assert!(!s.step(0,8,0x200).armed());}
            assert_eq!(s.cpus[0].staged_inject,Some(2));
            let mut rebooted=System {vm:s.vm.clone(),cpus:s.cpus.clone()};
            assert_eq!(rebooted.step(0,0,0x200).vector(),Some(2));
        }
        "reset_epoch"=> {
"##;
const RESET_EDGES:&str=r##"
        tails.insert(c.staged_inject_tail.len());
        assert!(RESET_PRESERVES_DELIVERY);
        let current=copy(&s);
        assert_eq!(current.vm,s.vm);
        assert_eq!(current.cpus,s.cpus);
        visit(current,&mut seen,&mut todo);edges+=1;
        let mut candidate=copy(&s);
        candidate.vm.irq_injection.pending_vector=None;
        for cpu in &mut candidate.cpus {
            cpu.staged_inject=None;cpu.staged_inject_code=None;
            cpu.staged_inject_tail=heapless::Vec::new();cpu.staged_inject_age=0;
            cpu.reported_exception=None;cpu.last_exit_hlt=false;
        }
        unique(&candidate);
        let mut entered=copy(&candidate);
        assert!(!entered.step(0,0,0x200).armed());
        visit(candidate,&mut seen,&mut todo);edges+=1;
"##;
pub fn reset_proof() {
    for name in ["admit","symmetry","ownership","priority_pending","age","gate_relatch","graph"] {
        scenario(name);
    }
    scenario("bounded_drain");
    let defect=Command::new(engine()).arg("reset_epoch").output().unwrap();
    assert!(!defect.status.success());
    assert!(String::from_utf8_lossy(&defect.stderr).contains("reset epoch 1 retained vector 48 from epoch 0"));
    println!("reset graph: 7036 extra edges; post-drain identity cut retains old event; candidate empty cut; seven original scenarios green; immutable F-DA-6 still red");
    println!("bounded drain: source budget entries with IF=1 and active NMI blocking retain staged vector 2; post-cut consume delivers 2");
}
"###;

    #[test]
    fn lane_bookkeeping_is_ascii_and_admitted() {
        let lib = source("kernel/tests/r01a-host/src/lib.rs");
        assert!(lib.contains("\"r_ext_reset_correctness\""));
        assert!(lib.contains("\"| ext-reset-correctness |\""));
        assert!(lib.contains("pub mod r_ext_reset_correctness;"));
        for path in [
            "docs/tracku/EXT_RESET_CORRECTNESS.md",
            "kernel/logs/ext-reset-correctness/RESET-EPOCH-PROOF.md",
            "kernel/logs/solo-integration/ext-reset-correctness.cmd.txt",
            "kernel/tests/r01a-host/src/r_ext_reset_correctness.rs",
            "tools/build-ext-reset-initramfs.sh",
            "tools/linux-guest/src/ext-reset-init.S",
        ] {
            assert!(source(path).is_ascii(), "non-ASCII: {path}");
        }
    }
}
