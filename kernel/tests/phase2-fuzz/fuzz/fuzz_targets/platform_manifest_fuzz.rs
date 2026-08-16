//! libFuzzer target: fuzzed CPU descriptors -> PlatformGraphBuilder ->
//! finalize -> CanonicalSnapshot (the kernel PlatformManifest).
//!
//! Retargeted port of the sealed sandbox harness
//! `veridian-platform-model/crates/platform-fuzz/fuzz_targets/pm4_manifest_fuzz.rs`
//! @ 9ebc6700944e100526195cfb71a94268105a908d (bodies unchanged; imports
//! re-rooted to the production kernel sources via the phase2-fuzz lib).
//! Any Err from add_node/finalize/from_graph is a legal fail-closed outcome.
#![no_main]

use libfuzzer_sys::fuzz_target;
use phase2_fuzz::platform::attributes::{ArchitectureClass, EnabledState};
use phase2_fuzz::platform::node::{CpuNode, PlatformNode};
use phase2_fuzz::platform::provenance::Provenance;
use phase2_fuzz::platform::{CanonicalSnapshot, GraphId, PlatformGraphBuilder};

fn byte(input: &[u8], index: usize) -> u8 {
    input.get(index % input.len().max(1)).copied().unwrap_or(0)
}

fuzz_target!(|input: &[u8]| {
    if input.is_empty() {
        return;
    }
    let mut builder = PlatformGraphBuilder::<16, 16>::try_new(GraphId::new(1)).unwrap();

    for step in 0..(input.len() / 4).min(5) {
        let offset = step * 4;
        let logical_index = u32::from(byte(input, offset));
        let hardware_id = u64::from(byte(input, offset + 1));
        let is_boot_cpu = byte(input, offset + 2) % 2 == 0;

        let node = PlatformNode::Cpu(CpuNode {
            logical_index,
            hardware_id,
            enabled: EnabledState::Enabled,
            is_boot_cpu,
            architecture: ArchitectureClass::X86_64,
            package_id: None,
            core_id: None,
            thread_id: None,
            provenance: Provenance::synthetic(0, 0),
        });

        let _ = builder.add_node(node);
    }

    if let Ok(graph) = builder.finalize() {
        let _ = CanonicalSnapshot::from_graph(&graph);
    }
});
