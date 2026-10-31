#![allow(missing_docs)]
//! CM-6C inspector rejection campaign: 10,000 typed mutations of valid frames,
//! every one rejected by the independent inspector, zero panics.

mod common;

use common::dynamic::{canonical_owned, dynamic_pair};
use common::inspector::inspect;
use crate::component_manifest_canonical::CanonicalEntrypoint;
use crate::component_manifest_types::{CapabilityRequest, OptionalLimit};
use crate::component_manifest_update_assessment::{
    encode_update_assessment_v1_into, encoded_len_update_assessment_v1, update_assessment_v1,
    UpdateAssessmentV1,
};

#[derive(Clone, Copy)]
struct Offsets {
    total_len: usize,
    before_arch: usize,
    before_backend: usize,
    before_entrypoint: usize,
    version_relation: usize,
    memory_relation: usize,
    cpu_relation: usize,
    storage_relation: usize,
    before_display: usize,
    display_present: bool,
    changed_count: usize,
    changed_tags: usize,
    changed_len: usize,
    provided_added_count: usize,
    provided_removed_count: usize,
    required_added_count: usize,
    required_removed_count: usize,
    required_added_first_item: Option<usize>,
    capability_added_count: usize,
    capability_removed_count: usize,
    capability_added_first_item: Option<usize>,
    capability_added_first_is_filesystem: bool,
    facts_flags_high: usize,
}

fn display_size(d: Option<crate::component_manifest_types::DisplayName>) -> usize {
    match d {
        None => 1,
        Some(v) => 1 + 2 + v.as_bytes().len(),
    }
}

fn byte_limit_size(l: OptionalLimit<crate::component_manifest_types::ByteCount>) -> usize {
    match l {
        OptionalLimit::Unspecified => 1,
        OptionalLimit::Limited(_) => 1 + 8,
    }
}

fn cpu_limit_size(l: OptionalLimit<crate::component_manifest_types::MilliCores>) -> usize {
    match l {
        OptionalLimit::Unspecified => 1,
        OptionalLimit::Limited(_) => 1 + 4,
    }
}

fn entrypoint_size(e: CanonicalEntrypoint) -> usize {
    let t = match e {
        CanonicalEntrypoint::Native(s) => s.as_bytes().len(),
        CanonicalEntrypoint::LinuxGuest(p) => p.as_bytes().len(),
    };
    1 + 2 + t
}

fn cap_item_len(req: CapabilityRequest) -> usize {
    match req {
        CapabilityRequest::Filesystem(_) => 3,
        CapabilityRequest::Network(_) => 4,
        CapabilityRequest::Device(_) => 3,
        CapabilityRequest::Service(v) => 1 + 2 + v.service_id().as_bytes().len() + 1,
        CapabilityRequest::Compute(_) => 3,
    }
}

fn compute_offsets(a: &UpdateAssessmentV1<'_>) -> Offsets {
    let before = a.before_manifest();
    let after = a.after_manifest();
    let delta = a.delta();

    let mut o: usize = 8;
    o += 4; // before manifest version
    o += 4; // after manifest version
    o += 2 + before.component_id().as_bytes().len();
    o += 12 + 1 + before.component_version().prerelease_bytes().len();
    o += 32;
    o += 12 + 1 + after.component_version().prerelease_bytes().len();
    o += 32;

    let before_display = o;
    let display_present = before.display_name().is_some();
    o += display_size(before.display_name());
    o += display_size(after.display_name());

    let before_arch = o;
    o += 1;
    o += 1; // after arch
    let before_backend = o;
    o += 1;
    o += 1; // after backend

    o += byte_limit_size(before.resource_limits().memory());
    o += byte_limit_size(after.resource_limits().memory());
    o += cpu_limit_size(before.resource_limits().cpu());
    o += cpu_limit_size(after.resource_limits().cpu());
    o += byte_limit_size(before.resource_limits().storage());
    o += byte_limit_size(after.resource_limits().storage());

    let before_entrypoint = o;
    o += entrypoint_size(before.entrypoint());
    o += entrypoint_size(after.entrypoint());

    let version_relation = o;
    o += 1;
    let memory_relation = o;
    o += 1;
    let cpu_relation = o;
    o += 1;
    let storage_relation = o;
    o += 1;

    let changed_count = o;
    o += 1;
    let changed_tags = o;
    let changed_len = delta.changed_len() as usize;
    o += changed_len;

    let provided = delta.provided_services();
    let provided_added_count = o;
    o += 1;
    for s in provided.added_iter() {
        o += 2 + s.as_bytes().len();
    }
    let provided_removed_count = o;
    o += 1;
    for s in provided.removed_iter() {
        o += 2 + s.as_bytes().len();
    }

    let required = delta.required_dependencies();
    let required_added_count = o;
    o += 1;
    let mut required_added_first_item = None;
    let mut first = true;
    for d in required.added_iter() {
        if first {
            required_added_first_item = Some(o);
            first = false;
        }
        let idlen = match d {
            crate::component_manifest_types::DependencyId::Service(s) => s.as_bytes().len(),
            crate::component_manifest_types::DependencyId::Component(c) => c.as_bytes().len(),
        };
        o += 1 + 2 + idlen;
    }
    let required_removed_count = o;
    o += 1;
    for d in required.removed_iter() {
        let idlen = match d {
            crate::component_manifest_types::DependencyId::Service(s) => s.as_bytes().len(),
            crate::component_manifest_types::DependencyId::Component(c) => c.as_bytes().len(),
        };
        o += 1 + 2 + idlen;
    }

    let capabilities = delta.capability_requests();
    let capability_added_count = o;
    o += 1;
    let mut capability_added_first_item = None;
    let mut capability_added_first_is_filesystem = false;
    let mut cfirst = true;
    for r in capabilities.added_iter() {
        if cfirst {
            capability_added_first_item = Some(o);
            capability_added_first_is_filesystem = matches!(r, CapabilityRequest::Filesystem(_));
            cfirst = false;
        }
        o += cap_item_len(r);
    }
    let capability_removed_count = o;
    o += 1;
    for r in capabilities.removed_iter() {
        o += cap_item_len(r);
    }

    let facts_flags_high = o + 1; // high byte of the final u16
    o += 2;

    Offsets {
        total_len: o,
        before_arch,
        before_backend,
        before_entrypoint,
        version_relation,
        memory_relation,
        cpu_relation,
        storage_relation,
        before_display,
        display_present,
        changed_count,
        changed_tags,
        changed_len,
        provided_added_count,
        provided_removed_count,
        required_added_count,
        required_removed_count,
        required_added_first_item,
        capability_added_count,
        capability_removed_count,
        capability_added_first_item,
        capability_added_first_is_filesystem,
        facts_flags_high,
    }
}

enum Mutation {
    MagicFlip(usize, u8),
    Major(u8),
    Minor(u8),
    TotalLenPlus(u16),
    TotalLenMinus(u16),
    TotalLenAbs(u16),
    Truncate(usize),
    Trailing(usize),
    ReservedBit(u8),
    Arch(u8),
    Backend(u8),
    Entrypoint(u8),
    VersionRelation(u8),
    ResourceRel(u8, usize),
    DisplayPresence,
    ChangedCountBig,
    ChangedDuplicate,
    ChangedOrder,
    ChangedInvalidTag,
    ProvidedCountBig,
    RequiredCountBig,
    CapabilityCountBig,
    ProvidedRemovedCountBig,
    RequiredRemovedCountBig,
    CapabilityRemovedCountBig,
    DependencyTag,
    CapabilityClass,
    QualifierTag,
}

impl Mutation {
    /// Apply the mutation; return None when not applicable to this frame.
    fn apply(&self, frame: &[u8], off: &Offsets) -> Option<Vec<u8>> {
        let mut f = frame.to_vec();
        match *self {
            Mutation::MagicFlip(byte, bit) => {
                f[byte] ^= bit;
                Some(f)
            }
            Mutation::Major(v) => {
                f[4] = v;
                Some(f)
            }
            Mutation::Minor(v) => {
                f[5] = v;
                Some(f)
            }
            Mutation::TotalLenPlus(delta) => {
                let cur = u16::from_le_bytes([f[6], f[7]]);
                let new = cur.saturating_add(delta);
                f[6..8].copy_from_slice(&new.to_le_bytes());
                Some(f)
            }
            Mutation::TotalLenMinus(delta) => {
                let cur = u16::from_le_bytes([f[6], f[7]]);
                let new = cur.saturating_sub(delta);
                f[6..8].copy_from_slice(&new.to_le_bytes());
                Some(f)
            }
            Mutation::TotalLenAbs(v) => {
                f[6..8].copy_from_slice(&v.to_le_bytes());
                Some(f)
            }
            Mutation::Truncate(k) => {
                if k == 0 || k >= f.len() {
                    return None;
                }
                f.truncate(f.len() - k);
                Some(f)
            }
            Mutation::Trailing(k) => {
                if k == 0 {
                    return None;
                }
                f.extend(std::iter::repeat(0xFFu8).take(k));
                Some(f)
            }
            Mutation::ReservedBit(bit) => {
                f[off.facts_flags_high] |= 1 << (bit - 8);
                Some(f)
            }
            Mutation::Arch(v) => {
                f[off.before_arch] = v;
                Some(f)
            }
            Mutation::Backend(v) => {
                f[off.before_backend] = v;
                Some(f)
            }
            Mutation::Entrypoint(v) => {
                f[off.before_entrypoint] = v;
                Some(f)
            }
            Mutation::VersionRelation(v) => {
                f[off.version_relation] = v;
                Some(f)
            }
            Mutation::ResourceRel(v, which) => {
                let base = match which {
                    0 => off.memory_relation,
                    1 => off.cpu_relation,
                    _ => off.storage_relation,
                };
                f[base] = v;
                Some(f)
            }
            Mutation::DisplayPresence => {
                if !off.display_present {
                    return None;
                }
                f[off.before_display] = 2;
                Some(f)
            }
            Mutation::ChangedCountBig => {
                f[off.changed_count] = 12;
                Some(f)
            }
            Mutation::ChangedDuplicate => {
                if off.changed_len < 2 {
                    return None;
                }
                f[off.changed_tags + 1] = f[off.changed_tags];
                Some(f)
            }
            Mutation::ChangedOrder => {
                if off.changed_len < 3 {
                    return None;
                }
                f[off.changed_tags + 2] = 1;
                Some(f)
            }
            Mutation::ChangedInvalidTag => {
                if off.changed_len < 1 {
                    return None;
                }
                f[off.changed_tags] = 12;
                Some(f)
            }
            Mutation::ProvidedCountBig => {
                f[off.provided_added_count] = 17;
                Some(f)
            }
            Mutation::RequiredCountBig => {
                f[off.required_added_count] = 33;
                Some(f)
            }
            Mutation::CapabilityCountBig => {
                f[off.capability_added_count] = 33;
                Some(f)
            }
            Mutation::ProvidedRemovedCountBig => {
                f[off.provided_removed_count] = 17;
                Some(f)
            }
            Mutation::RequiredRemovedCountBig => {
                f[off.required_removed_count] = 33;
                Some(f)
            }
            Mutation::CapabilityRemovedCountBig => {
                f[off.capability_removed_count] = 33;
                Some(f)
            }
            Mutation::DependencyTag => {
                let at = off.required_added_first_item?;
                f[at] = 3;
                Some(f)
            }
            Mutation::CapabilityClass => {
                let at = off.capability_added_first_item?;
                f[at] = 6;
                Some(f)
            }
            Mutation::QualifierTag => {
                let at = off.capability_added_first_item?;
                if !off.capability_added_first_is_filesystem {
                    return None;
                }
                f[at + 1] = 9;
                Some(f)
            }
        }
    }
}

fn build_plans() -> Vec<Mutation> {
    let mut plans = Vec::new();
    for byte in 0..4usize {
        for bit in 0..8u8 {
            plans.push(Mutation::MagicFlip(byte, 1 << bit));
        }
    }
    for v in [0u8, 2, 3, 255] {
        plans.push(Mutation::Major(v));
    }
    for v in [1u8, 2, 255] {
        plans.push(Mutation::Minor(v));
    }
    for d in [1u16, 2, 5, 100, 1000] {
        plans.push(Mutation::TotalLenPlus(d));
        plans.push(Mutation::TotalLenMinus(d));
    }
    plans.push(Mutation::TotalLenAbs(0));
    plans.push(Mutation::TotalLenAbs(7));
    plans.push(Mutation::TotalLenAbs(u16::MAX));
    for k in 1..=64usize {
        plans.push(Mutation::Truncate(k));
        plans.push(Mutation::Trailing(k));
    }
    for bit in 9..=15u8 {
        plans.push(Mutation::ReservedBit(bit));
    }
    for v in [0u8, 4, 200] {
        plans.push(Mutation::Arch(v));
    }
    for v in [0u8, 3, 200] {
        plans.push(Mutation::Backend(v));
        plans.push(Mutation::Entrypoint(v));
    }
    for v in [0u8, 4, 200] {
        plans.push(Mutation::VersionRelation(v));
    }
    for which in 0..3usize {
        for v in [0u8, 6, 200] {
            plans.push(Mutation::ResourceRel(v, which));
        }
    }
    plans.push(Mutation::DisplayPresence);
    plans.push(Mutation::ChangedCountBig);
    plans.push(Mutation::ChangedDuplicate);
    plans.push(Mutation::ChangedOrder);
    plans.push(Mutation::ChangedInvalidTag);
    plans.push(Mutation::ProvidedCountBig);
    plans.push(Mutation::RequiredCountBig);
    plans.push(Mutation::CapabilityCountBig);
    plans.push(Mutation::ProvidedRemovedCountBig);
    plans.push(Mutation::RequiredRemovedCountBig);
    plans.push(Mutation::CapabilityRemovedCountBig);
    plans.push(Mutation::DependencyTag);
    plans.push(Mutation::CapabilityClass);
    plans.push(Mutation::QualifierTag);
    plans
}

fn make_frame(seed: u64) -> (Vec<u8>, Offsets) {
    let (before_parts, after_parts) = dynamic_pair(seed);
    let before = canonical_owned(&before_parts);
    let after = canonical_owned(&after_parts);
    let assessment = update_assessment_v1(&before, &after).unwrap();
    let len = encoded_len_update_assessment_v1(&assessment);
    let mut buffer = vec![0u8; len as usize];
    let frame = encode_update_assessment_v1_into(&assessment, &mut buffer)
        .unwrap()
        .to_vec();
    let offsets = compute_offsets(&assessment);
    assert_eq!(offsets.total_len, frame.len(), "offset calculator drift");
    (frame, offsets)
}

#[test]
fn inspector_rejections_10000() {
    let plans = build_plans();
    let corpus_len = 40usize;
    let corpus: Vec<(Vec<u8>, Offsets)> = (0..corpus_len as u64).map(make_frame).collect();

    let total = 10_000u64;
    let mut mutated_frames = 0u64;
    let mut accepted_malformed = 0u64;
    let mut panics = 0u64;
    let mut targeted_used = 0u64;

    for seed in 0..total {
        let (frame, offsets) = &corpus[(seed as usize) % corpus_len];
        let plan = &plans[(seed as usize) % plans.len()];
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            match plan.apply(frame, offsets) {
                Some(mutated) => (mutated, true),
                None => {
                    // Fallback: always-invalid magic flip.
                    let mut m = frame.clone();
                    m[(seed as usize) % 4] ^= 1 << ((seed % 8) as u8);
                    (m, false)
                }
            }
        }));
        match result {
            Ok((mutated, targeted)) => {
                if targeted {
                    targeted_used += 1;
                }
                mutated_frames += 1;
                if inspect(&mutated).is_ok() {
                    accepted_malformed += 1;
                }
            }
            Err(_) => panics += 1,
        }
    }

    println!("mutated_frames={mutated_frames}");
    println!("targeted_mutations={targeted_used}");
    println!("accepted_malformed={accepted_malformed}");
    println!("panics={panics}");

    assert_eq!(mutated_frames, total);
    assert!(targeted_used > 0);
    assert_eq!(accepted_malformed, 0);
    assert_eq!(panics, 0);
}
