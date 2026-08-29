//! CM-6C canonical update assessment envelope.
//!
//! [`UpdateAssessmentV1`] binds exactly two borrowed `CanonicalManifestV3`
//! revisions, the [`RevisionDeltaV1`] comparing them, and the fact-only
//! [`UpdateCompatibilityFactsV1`] projection. It is evidence about a declared
//! difference; it is not a verdict, an approval, or an update operation.

use crate::component::canonical::CanonicalManifestV3;
use crate::component::lifecycle::{
    revision_delta_v1, update_compatibility_facts_v1, ComponentRevisionV1, RevisionDeltaErrorV1,
    RevisionDeltaV1, UpdateCompatibilityFactsV1,
};

/// Borrowed, bounded, policy-neutral evidence comparing two canonical
/// revisions of the same component.
///
/// An `UpdateAssessmentV1` can only be produced by [`update_assessment_v1`]
/// from two `CanonicalManifestV3` values. There are no public fields, no
/// alternative constructors, no setters, and no way to inject a revision,
/// delta, facts, fingerprint, counter, or flag directly. The envelope cannot
/// be made inconsistent with its manifests, revisions, delta, facts, binary
/// frame, or fingerprint.
///
/// The assessment owns no canonical manifest, declaration array, allocator,
/// clock, or runtime handle. It borrows everything through the embedded
/// [`RevisionDeltaV1`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UpdateAssessmentV1<'a> {
    delta: RevisionDeltaV1<'a>,
    facts: UpdateCompatibilityFactsV1,
}

impl<'a> UpdateAssessmentV1<'a> {
    /// Return the borrowed before manifest.
    pub const fn before_manifest(&self) -> &'a CanonicalManifestV3 {
        self.delta.before_manifest()
    }

    /// Return the borrowed after manifest.
    pub const fn after_manifest(&self) -> &'a CanonicalManifestV3 {
        self.delta.after_manifest()
    }

    /// Return the borrowed revision delta.
    pub const fn delta(&self) -> &RevisionDeltaV1<'a> {
        &self.delta
    }

    /// Return the fact projection.
    pub const fn facts(&self) -> &UpdateCompatibilityFactsV1 {
        &self.facts
    }

    /// Return the revision derived from the before manifest.
    pub const fn before_revision(&self) -> &ComponentRevisionV1 {
        self.delta.before_revision()
    }

    /// Return the revision derived from the after manifest.
    pub const fn after_revision(&self) -> &ComponentRevisionV1 {
        self.delta.after_revision()
    }
}

/// Construct the only public assessment envelope from two canonical manifests.
///
/// The function:
///
/// 1. calls [`revision_delta_v1`], propagating
///    [`RevisionDeltaErrorV1::ComponentIdentityMismatch`] exactly;
/// 2. projects [`update_compatibility_facts_v1`] from that delta;
/// 3. stores the delta and the resulting facts.
///
/// It accepts no external revision, fingerprint, counter, or flag.
#[allow(clippy::result_large_err)]
pub fn update_assessment_v1<'a>(
    before: &'a CanonicalManifestV3,
    after: &'a CanonicalManifestV3,
) -> Result<UpdateAssessmentV1<'a>, RevisionDeltaErrorV1> {
    let delta = revision_delta_v1(before, after)?;
    let facts = update_compatibility_facts_v1(&delta);
    Ok(UpdateAssessmentV1 { delta, facts })
}
