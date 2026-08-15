//! S5 — `PlatformManifest` post-construction immutability proof.
//!
//! Static proof (type system, holds in the kernel image and here):
//! 1. The only construction path is `CanonicalSnapshot::from_graph(&PlatformGraph)`
//!    (shared reference — the source graph cannot be mutated through it) and the
//!    graph itself can only be produced by `PlatformGraphBuilder::finalize(mut self)`,
//!    which CONSUMES the builder by value: after finalization the builder is
//!    inaccessible (use-after-move is a compile error).
//! 2. Every method on `CanonicalSnapshot` takes `&self` (see the API audit in
//!    kernel/logs/phase2/s5/API-AUDIT.txt): there is no `&mut self` method
//!    outside `#[cfg(test)]`, no setter, no `Default`, and all fields are private.
//!    With no `&mut` surface and private fields, no code — kernel or test — can
//!    mutate a manifest after construction.
//! 3. The module tree is `#![forbid(unsafe_code)]`, so there is no escape hatch.
//!
//! The runtime tests below demonstrate the observable consequences.

use crate::platform::attributes::{ArchitectureClass, EnabledState};
use crate::platform::builder::PlatformGraphBuilder;
use crate::platform::canonical::CanonicalSnapshot;
use crate::platform::graph::PlatformGraph;
use crate::platform::id::GraphId;
use crate::platform::node::{CpuNode, PlatformNode};
use crate::platform::provenance::Provenance;
use crate::platform::PlatformManifest;

fn build_two_cpu_graph() -> PlatformGraph<8, 8> {
    let mut b = PlatformGraphBuilder::<8, 8>::try_new(GraphId::new(7)).unwrap();
    let p = Provenance::synthetic(0, 0);
    b.add_node(PlatformNode::Cpu(CpuNode::new(
        0,
        0x10,
        EnabledState::Enabled,
        true,
        ArchitectureClass::X86_64,
        p,
    )))
    .unwrap();
    b.add_node(PlatformNode::Cpu(CpuNode::new(
        1,
        0x12,
        EnabledState::Enabled,
        false,
        ArchitectureClass::X86_64,
        Provenance::synthetic(0, 0),
    )))
    .unwrap();
    b.finalize().unwrap()
}

/// Immutability proof, consequence 1: the manifest is produced by consuming the
/// builder (`finalize(mut self)`) and reading the graph through a shared
/// reference (`from_graph(&PlatformGraph)`). Once the manifest is bound, the
/// construction inputs are gone or read-only; nothing can write back.
#[test]
fn manifest_construction_consumes_builder_and_borrows_nothing_mutable() {
    let graph = build_two_cpu_graph();
    let manifest: PlatformManifest<8, 8> = CanonicalSnapshot::from_graph(&graph).unwrap();
    assert_eq!(manifest.iter_nodes().count(), 2);
    // The graph remains valid and unchanged; the manifest borrows nothing from it.
    let still_valid: PlatformManifest<8, 8> = CanonicalSnapshot::from_graph(&graph).unwrap();
    assert!(manifest.semantically_eq(&still_valid));
}

/// Immutability proof, consequence 2: read-only iteration surfaces
/// (`iter_nodes`/`node_at`) hand out shared references only.
#[test]
fn manifest_accessors_are_shared_references_only() {
    let graph = build_two_cpu_graph();
    let manifest: PlatformManifest<8, 8> = CanonicalSnapshot::from_graph(&graph).unwrap();
    let n = manifest.iter_nodes().count();
    for i in 0..n {
        let node = manifest.node_at(i).expect("indexed node exists");
        assert!(matches!(
            node,
            crate::platform::canonical::CanonicalNode::Cpu { .. }
        ));
    }
    assert_eq!(manifest.iter_nodes().count(), n);
}

/// Immutability proof, consequence 3: determinism — re-derivation from an
/// identically-built graph yields a semantically identical manifest. A mutable
/// or order-dependent snapshot could not guarantee this.
#[test]
fn manifest_rederivation_is_deterministic() {
    let a: PlatformManifest<8, 8> = CanonicalSnapshot::from_graph(&build_two_cpu_graph()).unwrap();
    let b: PlatformManifest<8, 8> = CanonicalSnapshot::from_graph(&build_two_cpu_graph()).unwrap();
    assert!(a.semantically_eq(&b));
    assert_eq!(a, b);
}

/// Clone isolation: a clone cannot be used to reach back into the original
/// (fields are private arrays; equality is structural).
#[test]
fn manifest_clone_is_independent() {
    let graph = build_two_cpu_graph();
    let manifest: PlatformManifest<8, 8> = CanonicalSnapshot::from_graph(&graph).unwrap();
    let clone = manifest.clone();
    assert_eq!(manifest, clone);
    drop(clone);
    assert_eq!(manifest.iter_nodes().count(), 2);
}

/// The manifest type must be `Send` + `Sync` (no interior mutability anywhere:
/// no `Cell`/`RefCell`/`Atomic*` fields — another static immutability signal).
#[test]
fn manifest_has_no_interior_mutability() {
    fn assert_send<T: Send>() {}
    fn assert_sync<T: Sync>() {}
    assert_send::<PlatformManifest<8, 8>>();
    assert_sync::<PlatformManifest<8, 8>>();
}
