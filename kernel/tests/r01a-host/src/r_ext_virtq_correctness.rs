//! EXT-VIRTQ: production-executed split-queue products and fixed-state pins.
#[cfg(test)]
mod tests {
    use std::{fs, path::PathBuf, process::Command, sync::OnceLock};

    /* Re-anchor (s06-l8): db5a98f4e -> 5c793c97f. The old anchor is the
     * ext-virtq rebase base; 181 integration commits (85 kernel/src files)
     * landed since, so the frozen-scope diff could never be empty. 5c793c97f
     * is this lane's base (worktree reflog) and the lane adds no scoped file. */
    const BASE: &str = "5c793c97ff9d466d57f62a92bc84e864220d3ae6";
    fn root() -> PathBuf {
        std::env::var_os("R01A_HOST_REPO_ROOT")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../.."))
    }
    fn source(path: &str) -> String {
        fs::read_to_string(root().join(path)).unwrap()
    }
    fn function(text: &str, name: &str) -> String {
        let start = text.find(name).unwrap();
        let body = start + text[start..].find('{').unwrap();
        let mut depth = 0;
        for (i, c) in text[body..].char_indices() {
            if c == '{' {
                depth += 1;
            }
            if c == '}' {
                depth -= 1;
                if depth == 0 {
                    return text[start..body + i + 1].to_owned();
                }
            }
        }
        panic!("unclosed production item {name}")
    }
    fn products() -> &'static str {
        static OUTPUT: OnceLock<String> = OnceLock::new();
        OUTPUT.get_or_init(|| {
            let dir = root().join("target/ext-virtq-correctness-host");
            let _generator_turn = crate::source_pins::generator_turn();
            let output = Command::new("python3")
                .arg(root().join("docs/verification/run-virtq-products.py"))
                .args(["--repo"]).arg(root())
                .args(["--out"]).arg(&dir)
                .args(["--scenario", "all"])
                .output().unwrap();
            let stdout = String::from_utf8(output.stdout).unwrap();
            print!("{stdout}");
            assert!(output.status.success(), "production products failed: {stdout}\n{}", String::from_utf8_lossy(&output.stderr));
            // Independently check every snapshot input hash against current
            // source. The builder writes hashes before adding scaffolding.
            let _generator_turn = crate::source_pins::generator_turn();
            let check = Command::new("python3").arg("-c").arg(
                /* Re-aim (ext-cfgspace): boot gained eoi_bus.rs before
                 * this lane. Validate the entire current source file set
                 * and every hash; a positional 26-input census poisoned
                 * OnceLock and reran the graph for every dependent pin. */
                "import hashlib,json,pathlib,sys; r=pathlib.Path(sys.argv[1]); p=pathlib.Path(sys.argv[2]); i=json.loads(p.read_text()); expected={str(f.relative_to(r)) for d in ['vmm_smoke/src/boot','vmm_smoke/src/virtio'] for f in (r/d).glob('*.rs')}|{'vmm_smoke/src/linux_leg.rs'}; assert set(i)==expected; assert all(hashlib.sha256((r/f).read_bytes()).hexdigest()==h for f,h in i.items())"
            ).arg(root()).arg(dir.join("inputs.json")).output().unwrap();
            assert!(check.status.success(), "snapshot/current-source mismatch");
            stdout
        })
    }
    fn green(name: &str, states: usize, edges: u64) {
        assert!(products().contains(&format!(
            "{name}: {states} states; {edges} transitions; 0 violations;"
        )));
        assert!(products().contains(&format!(
            "{name}: 0 states cannot reach a terminal via safe edges"
        )));
    }

    #[test]
    fn production_bound_machinery_and_snapshot_contract() {
        let builder = source("docs/verification/run-virtq-products.py");
        for needle in [
            "shutil.copytree",
            "hashlib.sha256",
            "proof_seed",
            "proof_key",
            "fn w14_deliver(",
            "fn w24_reirq(",
            "lapic.take_ipi()",
        ] {
            assert!(builder.contains(needle), "missing binding {needle}");
        }
        let machine = source("kernel/tests/r01a-host/src/pm_tests/virtq_graph_products.rs");
        for needle in [
            "VecDeque",
            "parents",
            "predecessors",
            "reaches_terminal",
            "if let Some(reason) = violation",
            "explicit graph state bound reached",
        ] {
            assert!(machine.contains(needle), "missing graph machinery {needle}");
        }
        assert!(source("kernel/tests/r01a-host/src/pm_tests.rs")
            .contains("pub mod virtq_graph_products;"));
        let counts = crate::pm_tests::virtq_graph_products::Counts::default();
        assert_eq!((counts.states, counts.violations), (0, 0));
    }
    #[test]
    fn used_idx_monotonic_modular_progress_and_complete_wrap() {
        green("composition aggregate", 294216, 3085632);
        assert!(products().contains("used-index wrap cycle: 65536 states; 65536 completion transitions; 0 violations; 393216 event decisions; exact full-state closure"));
        for origin in [0, 65534, 65535] {
            for indirect in [false, true] {
                for event in [false, true] {
                    assert!(products().contains(&format!(
                        "composition origin={origin} indirect={indirect} event={event}:"
                    )));
                }
            }
        }
    }
    #[test]
    fn descriptor_conservation_and_fair_progress() {
        green("composition aggregate", 294216, 3085632);
        assert!(products()
            .contains("188448 completion edges; 72480 fired edges; 115968 suppressed edges;"));
        green("devices aggregate", 84, 144);
    }
    #[test]
    fn suppression_iff_used_event_positive_and_negative() {
        green("composition aggregate", 294216, 3085632);
        assert!(products().contains(
            "EVENT_IDX arithmetic: 1572864 cases; 0 crossing mismatches; all 65536 event residues"
        ));
        assert!(products().contains("driver avail_event direction: bound; continuously polled device, driver notification suppression not part of composition"));
        for kind in 0..3 {
            assert!(products().contains(&format!("device kind={kind} indirect=true malformed=false: 7 states; 12 transitions; 0 violations; 4 completion edges; 2 fired edges; 2 suppressed edges;")));
        }
    }
    #[test]
    fn doorbell_two_vcpu_atomicity_and_per_queue_decode() {
        green("composition aggregate", 294216, 3085632);
        assert!(products().contains("notify decode: 12293 cases; 0 queue/address mismatches"));
        let leg = source("vmm_smoke/src/linux_leg.rs");
        assert!(
            leg.find("let ap_io = smp.take_io();").unwrap()
                < leg.find("match run_result {").unwrap()
        );
        for device in ["w11_blk", "w12_net", "w13_rng", "w22_con"] {
            assert!(leg.contains(&format!("match {device}.transport().notify_decode(p0)")));
        }
        for queue in ["crate::virtio::net::Q_TX", "crate::virtio::console::Q_TX"] {
            assert!(leg.contains(&format!("if notify_qid == {queue}")));
        }
    }
    #[test]
    fn msix_isolation_including_masks_shared_and_absent_bindings() {
        green("routing aggregate", 4096, 16384);
        assert!(products().contains("routing matrix roots: 1024; vectors 0/1/2/NONE; MEM/MSI-X/function/entry masks exhaustive"));
    }
    #[test]
    fn reset_during_outstanding_work_cancels_old_epoch() {
        green("reset aggregate", 214, 1072);
        assert!(products().contains("18 reset edges; 0 rejection edges; 8 terminal states"));
    }
    #[test]
    fn indirect_event_support_and_ring_reset_honest_refusal() {
        assert!(products().contains("feature absence: 8 actual negotiations refused; RING_RESET and RING_PACKED never offered by all four devices"));
        assert!(products().contains("indirect unnegotiated: refused; avail/used cursors unchanged"));
        let pci = source("vmm_smoke/src/virtio/pci.rs");
        for bit in [
            "pub const VIRTIO_F_INDIRECT_DESC: u64 = 1 << 28;",
            "pub const VIRTIO_F_EVENT_IDX: u64 = 1 << 29;",
        ] {
            assert!(pci.contains(bit));
        }
        assert!(!pci.contains("VIRTIO_F_RING_RESET: u64"));
        for name in ["blk", "net", "rng", "console"] {
            assert!(source(&format!("vmm_smoke/src/virtio/{name}.rs"))
                .contains("VirtioPciDevice::new("));
        }
    }
    #[test]
    fn defect_indirect_shell_does_not_consume_payload_budget() {
        green("composition aggregate", 294216, 3085632);
        green("devices aggregate", 84, 144);
        let queue = source("vmm_smoke/src/virtio/queue.rs");
        assert!(function(&queue, "fn walk_indirect(").contains("usize::from(self.size()) + 1"));
        let leg = source("vmm_smoke/src/linux_leg.rs");
        assert!(leg.contains("const W11_QMAX: u16 = 128;"));
        assert_eq!(leg.matches("W11_QMAX as usize + 8").count(), 4);
    }
    #[test]
    fn defect_suppressed_completion_advances_decision_cursor() {
        green("composition aggregate", 294216, 3085632);
        let pci = source("vmm_smoke/src/virtio/pci.rs");
        let body = function(&pci, "pub fn raise_queue_irq(");
        assert!(body.find("e.note_irq_eval();").unwrap() < body.find("if !fire").unwrap());
        let queue = source("vmm_smoke/src/virtio/queue.rs");
        assert!(function(&queue, "pub fn needs_irq(")
            .contains("self.used_published == self.used_at_last_irq_eval"));
    }
    #[test]
    fn defect_needs_reset_latch_refuses_repaired_chain_until_reset() {
        green("rejection aggregate", 45, 80);
        green("devices aggregate", 84, 144);
        for name in ["blk", "net", "rng", "console"] {
            let body = function(
                &source(&format!("vmm_smoke/src/virtio/{name}.rs")),
                "fn pop(",
            );
            assert!(
                body.find("self.dev.needs_reset()").unwrap() < body.find("e.pop_avail").unwrap()
            );
            assert!(body.contains("VirtioPciError::DeviceNeedsReset"));
        }
    }
    #[test]
    fn defect_sticky_isr_does_not_repost_msi() {
        let body = function(&source("vmm_smoke/src/linux_leg.rs"), "fn w24_reirq(");
        assert!(!body.contains("msi_write"));
        green("vcpu MSI leg", 957, 3172);
        assert!(!products().contains("WITNESS"));
        assert!(
            products().contains("vcpu MSI leg: 0 states cannot reach a terminal via safe edges")
        );
    }
    #[test]
    fn defect_union_fanotify_census_blocks_close_before_relay() {
        // Historical d55 union had 26 missing guard terminators. Extracted
        // queue/helper products alone cannot reject a syntax error elsewhere
        // in run(); pin whole-file parsing alongside the rederived MSI leg.
        let check = Command::new("rustfmt")
            .args([
                "--edition",
                "2024",
                "--config",
                "skip_children=true",
                "--emit",
                "stdout",
            ])
            .arg(root().join("vmm_smoke/src/linux_leg.rs"))
            .output()
            .unwrap();
        assert!(
            check.status.success(),
            "whole production leg does not parse: {}",
            String::from_utf8_lossy(&check.stderr)
        );
        let leg = source("vmm_smoke/src/linux_leg.rs");
        for (mark, counter) in [
            ("init", "ini"),
            ("fni", "fni"),
            ("eno", "eno"),
            ("fil", "fil"),
            ("inv", "inv"),
            ("mrk", "mrk"),
            ("wr", "wr"),
            ("rd", "rd"),
            ("ign", "ign"),
            ("rmv", "rmv"),
            ("unq", "unq"),
            ("ega", "ega"),
            ("all", "all"),
        ] {
            let guard = format!("contains(\"w25fn {mark} \") {{");
            assert_eq!(leg.matches(&guard).count(), 2);
            for suffix in leg.split(&guard).skip(1) {
                let mut lines = suffix.lines().filter(|line| !line.trim().is_empty());
                assert_eq!(
                    lines.next().unwrap().trim(),
                    format!("w25fn_{counter} += 1;")
                );
                assert_eq!(lines.next().unwrap().trim(), "}");
            }
        }
        green("vcpu MSI leg", 957, 3172);
    }
    #[test]
    fn auxiliary_blk_oracle_counts_sector_coverage() {
        green("devices aggregate", 84, 144);
        let model = source("docs/verification/virtq-products.rs");
        assert!(model.contains("sector_reads: BTreeMap<u64, usize>"));
        assert!(model.contains("n.backend.sector_reads.clear()"));
        assert!(!model.contains("backend.reads == count * 512"));
        assert!(
            source("docs/verification/EXT_VIRTQ_CORRECTNESS_CONTINUATION_STOP.md")
                .contains("76 states / 132 transitions / 4 violations")
        );
    }
    #[test]
    fn carrier_bound_and_historical_spec_record_are_honest() {
        let carrier =
            source("kernel/logs/ext-virtq-correctness/carrier-release.host-smp1-m768.log");
        assert!(carrier.contains("carrier unavailable: no /dev/kvm"));
        assert!(carrier.contains("guest-mark coverage: not-run"));
        assert!(carrier
            .contains("composition aggregate: 294216 states; 3085632 transitions; 0 violations;"));
        let record = source("docs/verification/EXT_VIRTQ_CORRECTNESS.md");
        assert!(
            record.contains("virtq-event-direction.rs")
                && record.contains("EXT_VIRTQ_CORRECTNESS_STOP.md")
        );
        assert!(record.contains("avail_event") && record.contains("used_event"));
    }
    #[test]
    fn census_module_rows_stage_and_scope() {
        let lib = source("kernel/tests/r01a-host/src/lib.rs");
        assert_eq!(
            lib.lines()
                .filter(|line| line.starts_with("pub mod r_"))
                .count(),
            crate::pins::R01A_LIB_RS_MODS // Re-aim (sweep-ext-virtq): integrator re-anchor
                // (ambient committed-delta): 896 at the ext-virtq
                // re-aim, 900 at this lane's merge-base, +1 this
                // lane's own decl.
         /* heal (w25-heal-derived, r_ext_virtq_correctness::census_module_rows_stage_and_scope): 901 -> 1060 -- live recount
            heal (s06-l8, same census test): 1060 -> 1254 -- live recount at s06/l8-cfgspace;
            1254 unique decls, 0 duplicates, every decl has a module file */ );
        // END decl: ours at merge; successors append after --
        // ours-or-successor, not a frozen last-place claim.
        let last_decl = lib
            .lines()
            .filter(|l| l.starts_with("pub mod "))
            .last()
            .unwrap_or("");
        assert!(
            last_decl == "pub mod r_ext_virtq_correctness;" || crate::successor_admits(last_decl),
            "last END decl is {last_decl:?}; ours must append"
        );
        let modules = &lib[lib.find("const MODS:").unwrap()..lib.find("const ROWS:").unwrap()];
        assert!(
            modules.find("\"r_ext_vcpu_init\"").unwrap()
                < modules.find("\"r_ext_virtq_correctness\"").unwrap()
        );
        assert!(
            modules.find("\"r_ext_virtq_correctness\"").unwrap()
                < modules.find("\"r_ext_vmcs_state\"").unwrap()
        );
        let rows = &lib[lib.find("const ROWS:").unwrap()..];
        assert!(
            rows.find("\"| ext-vcpu-init |\"").unwrap()
                < rows.find("\"| ext-virtq-correctness |\"").unwrap()
        );
        assert!(
            rows.find("\"| ext-virtq-correctness |\"").unwrap()
                < rows.find("\"| ext-vmcs-state |\"").unwrap()
        );
        let tracku = source("TRACK-U-NATIVE-USERLAND.md");
        let last_row = tracku.trim_end().lines().last().unwrap_or("");
        assert!(
            last_row.starts_with("| ext-virtq-correctness |") || crate::successor_admits(last_row),
            "TRACK-U last row is {last_row:?}; ours must append"
        );
        assert!(source("init/src/loader.rs").contains("ext-virtq-correctness"));
        for line in [
            "!kernel/logs/ext-virtq-correctness/**/*.log",
            "!kernel/logs/ext-virtq-correctness/**/*.txt",
        ] {
            assert!(source(".gitignore").contains(line));
        }
        for scope in ["kernel/src", "shared", "libveridian"] {
            let out = Command::new("git")
                .arg("-C")
                .arg(root())
                .args(["diff", "--name-only", BASE, "--", scope])
                .output()
                .unwrap();
            assert!(
                out.status.success() && out.stdout.is_empty(),
                "frozen scope delta {scope}"
            );
        }
    }
}
