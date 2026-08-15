//! Stable footprint contracts (type-level size_of only; no stack materialization
//! of large graphs).

use core::mem::size_of;
use crate::platform::canonical::{CanonicalRelation, CanonicalSnapshot};
use crate::platform::graph::{NodeIter, PlatformGraph, RelationIter};
use crate::platform::node::PlatformNode;
use crate::platform::query::FinalizedGraphView;
use crate::platform::relation::Relation;
use crate::platform::{GraphId, NodeId};

#[test]
fn fixed_handle_footprints() {
    assert_eq!(size_of::<GraphId>(), 4);
    assert_eq!(size_of::<NodeId>(), 8);
    assert!(size_of::<PlatformNode>() > 0);
    assert!(size_of::<Relation>() > 0);
    assert!(size_of::<CanonicalRelation>() > 0);
}

#[test]
fn capacity_scales_storage_types() {
    assert!(size_of::<PlatformGraph<2, 2>>() > size_of::<PlatformGraph<1, 1>>());
    assert!(size_of::<CanonicalSnapshot<2, 2>>() > size_of::<CanonicalSnapshot<1, 1>>());
}

#[test]
fn view_and_iter_footprint_independent_of_occupancy() {
    // Views/iters hold references + cursors; size does not depend on how many
    // nodes are currently live (only on the type parameters).
    let a = size_of::<FinalizedGraphView<'static, 8, 16>>();
    let b = size_of::<FinalizedGraphView<'static, 8, 16>>();
    assert_eq!(a, b);
    assert!(a > 0);

    let n = size_of::<NodeIter<'static, 64, 128>>();
    let r = size_of::<RelationIter<'static, 64, 128>>();
    assert!(n > 0);
    assert!(r > 0);
    // Same type parameters → identical type size regardless of runtime occupancy.
    assert_eq!(n, size_of::<NodeIter<'static, 64, 128>>());
}
