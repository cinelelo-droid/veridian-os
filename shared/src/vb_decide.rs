//! VeridianOS Linux-bridge (Lane 5, Wave-6): pure vbridge decision core.
//!
//! Two total, host-testable decision functions with no session machine,
//! no codec, no wire and no guest daemon (per ADR-0016):
//!
//! * [`negotiate_version`] — HELLO version negotiation with one error
//!   variant per failure mode.
//! * [`route_class_family`] — class + function-family routing to a
//!   handler id with one error variant per failure mode.
//!
//! Provenance: verified against `origin/alpha/l5-linux-bridge`
//! (`shared/src/vbridge_contract.rs`) before authoring. The alpha
//! source has NO pure form of either decision: its
//! `negotiate_version(peer_min, peer_max) -> Option<u16>` collapses
//! every failure into `None`, and it has no routing function, no
//! handler ids and no family-membership check at all. Both decisions
//! below are therefore AUTHORED (typed-error refinements of the alpha
//! semantics: greatest version inside both windows; families routable
//! only inside their class). The error taxonomy, precedence rules and
//! the routable set are documented on the items themselves.
//!
//! `no_std`-clean, dependency-free, `const`-evaluable; consumes the
//! [`crate::vbridge_contract`] constants, never magic numbers.

use crate::vbridge_contract::{
    VB_CLASS_CTL, VB_CLASS_FUNC, VB_FUNC_CLASS_BLK, VB_FUNC_CLASS_NET, VB_VERSION_MAX,
    VB_VERSION_MIN,
};

// ── Version negotiation ──────────────────────────────────────────────

/// HELLO version-negotiation failure. One variant per failure mode —
/// a refusal is always typed, never a silent fallback.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VbVersionError {
    /// The peer window admits no common version and the cause is not
    /// one of the directed cases below: the window pair as given is
    /// empty (e.g. our own window is inverted). Unreachable with the
    /// frozen [1,1] window through [`negotiate_version`]; reachable
    /// through [`negotiate_version_in`] with `our_min > our_max`.
    NoOverlap,
    /// The peer window itself is empty (`peer_min > peer_max`).
    InvertedWindow,
    /// The peer window lies entirely below ours
    /// (`peer_max < our_min`).
    PeerBelowMin,
    /// The peer window lies entirely above ours
    /// (`peer_min > our_max`).
    PeerAboveMax,
}

/// HELLO version negotiation over explicit windows: the greatest
/// version inside both windows.
///
/// Evaluation order (first match wins):
/// 1. `peer_min > peer_max` → [`VbVersionError::InvertedWindow`].
/// 2. `our_min > our_max` → [`VbVersionError::NoOverlap`].
/// 3. `peer_max < our_min` → [`VbVersionError::PeerBelowMin`].
/// 4. `peer_min > our_max` → [`VbVersionError::PeerAboveMax`].
/// 5. Otherwise `max(peer_min, our_min) <= min(peer_max, our_max)`
///    holds and the upper end is returned.
pub const fn negotiate_version_in(
    peer_min: u16,
    peer_max: u16,
    our_min: u16,
    our_max: u16,
) -> Result<u16, VbVersionError> {
    if peer_min > peer_max {
        return Err(VbVersionError::InvertedWindow);
    }
    if our_min > our_max {
        return Err(VbVersionError::NoOverlap);
    }
    if peer_max < our_min {
        return Err(VbVersionError::PeerBelowMin);
    }
    if peer_min > our_max {
        return Err(VbVersionError::PeerAboveMax);
    }
    let hi = if peer_max < our_max { peer_max } else { our_max };
    Ok(hi)
}

/// HELLO version negotiation against this implementation's window
/// ([`VB_VERSION_MIN`], [`VB_VERSION_MAX`]): the greatest version
/// inside both windows. See [`negotiate_version_in`] for the
/// evaluation order.
pub const fn negotiate_version(peer_min: u16, peer_max: u16) -> Result<u16, VbVersionError> {
    negotiate_version_in(peer_min, peer_max, VB_VERSION_MIN, VB_VERSION_MAX)
}

// ── Class routing ────────────────────────────────────────────────────

/// Function-family code carried alongside [`VB_CLASS_CTL`].
///
/// AUTHORED (not in the alpha contract, which defines no family code
/// for the control class): the CTL class carries lifecycle traffic,
/// not function payloads, so its family slot must read "none" (0) —
/// any real family there is a membership error, never a route.
pub const VB_FUNC_CLASS_NONE: u16 = 0;

/// Routable handler ids. AUTHORED (the alpha contract defines no
/// handler ids): one id per handler the router can target.
pub const VB_HANDLER_CTL: u16 = 0;
/// Block-function handler id (see [`VB_HANDLER_CTL`]).
pub const VB_HANDLER_BLK: u16 = 1;
/// Net-function handler id (see [`VB_HANDLER_CTL`]).
pub const VB_HANDLER_NET: u16 = 2;

/// The handler a (class, family) pair routes to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VbHandler {
    /// Session/control handler.
    Ctl,
    /// Block-function handler.
    Blk,
    /// Net-function handler.
    Net,
}

impl VbHandler {
    /// The handler's id ([`VB_HANDLER_CTL`] / [`VB_HANDLER_BLK`] /
    /// [`VB_HANDLER_NET`]).
    pub const fn id(self) -> u16 {
        match self {
            VbHandler::Ctl => VB_HANDLER_CTL,
            VbHandler::Blk => VB_HANDLER_BLK,
            VbHandler::Net => VB_HANDLER_NET,
        }
    }
}

/// Class + function-family routing failure. One variant per mode.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VbRouteError {
    /// `class` is neither [`VB_CLASS_CTL`] nor [`VB_CLASS_FUNC`].
    UnknownClass,
    /// `family` is none of [`VB_FUNC_CLASS_NONE`],
    /// [`VB_FUNC_CLASS_BLK`], [`VB_FUNC_CLASS_NET`].
    UnknownFamily,
    /// A known family in a class that does not serve it: anything but
    /// [`VB_FUNC_CLASS_NONE`] under [`VB_CLASS_CTL`], anything but
    /// BLK/NET under [`VB_CLASS_FUNC`].
    FamilyNotInClass,
}

/// Whether `family` is an allocated family code (the authored
/// [`VB_FUNC_CLASS_NONE`] included).
pub const fn family_known(family: u16) -> bool {
    family == VB_FUNC_CLASS_NONE || family == VB_FUNC_CLASS_BLK || family == VB_FUNC_CLASS_NET
}

/// Route a (class, func-family) pair to its handler.
///
/// The documented routable set — exactly these pairs return `Ok`,
/// nothing else:
/// * (`VB_CLASS_CTL`, `VB_FUNC_CLASS_NONE`) → [`VbHandler::Ctl`].
/// * (`VB_CLASS_FUNC`, `VB_FUNC_CLASS_BLK`) → [`VbHandler::Blk`].
/// * (`VB_CLASS_FUNC`, `VB_FUNC_CLASS_NET`) → [`VbHandler::Net`].
///
/// Precedence (first match wins): unknown class beats everything
/// ([`VbRouteError::UnknownClass`]); then unknown family
/// ([`VbRouteError::UnknownFamily`]); then a known family outside its
/// class ([`VbRouteError::FamilyNotInClass`]).
pub const fn route_class_family(class: u16, family: u16) -> Result<VbHandler, VbRouteError> {
    if class != VB_CLASS_CTL && class != VB_CLASS_FUNC {
        return Err(VbRouteError::UnknownClass);
    }
    if !family_known(family) {
        return Err(VbRouteError::UnknownFamily);
    }
    match (class, family) {
        (VB_CLASS_CTL, VB_FUNC_CLASS_NONE) => Ok(VbHandler::Ctl),
        (VB_CLASS_FUNC, VB_FUNC_CLASS_BLK) => Ok(VbHandler::Blk),
        (VB_CLASS_FUNC, VB_FUNC_CLASS_NET) => Ok(VbHandler::Net),
        _ => Err(VbRouteError::FamilyNotInClass),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // ── Version negotiation ──

    #[test]
    fn version_exact_window_negotiates() {
        // Frozen window is [1,1]: exact-min and exact-max coincide.
        assert_eq!(negotiate_version(VB_VERSION_MIN, VB_VERSION_MAX), Ok(1));
        assert_eq!(negotiate_version(1, 1), Ok(1));
    }

    #[test]
    fn version_straddles_and_wide_windows_clamp() {
        assert_eq!(negotiate_version(0, 4), Ok(1));
        assert_eq!(negotiate_version(0, 1), Ok(1));
        assert_eq!(negotiate_version(1, 9), Ok(1));
        assert_eq!(negotiate_version(0, u16::MAX), Ok(1));
        // Greatest version inside both windows wins, not the floor.
        assert_eq!(negotiate_version_in(3, 9, 1, 5), Ok(5));
        assert_eq!(negotiate_version_in(0, 2, 1, 5), Ok(2));
    }

    #[test]
    fn version_adjacent_outside_is_directed() {
        // Adjacent-below the frozen floor: peer below min.
        assert_eq!(negotiate_version(0, 0), Err(VbVersionError::PeerBelowMin));
        // Adjacent-above the frozen ceiling: peer above max.
        assert_eq!(negotiate_version(2, 2), Err(VbVersionError::PeerAboveMax));
        assert_eq!(negotiate_version(2, 9), Err(VbVersionError::PeerAboveMax));
    }

    #[test]
    fn version_inverted_window_is_own_error() {
        assert_eq!(
            negotiate_version(5, 3),
            Err(VbVersionError::InvertedWindow)
        );
        assert_eq!(
            negotiate_version(1, 0),
            Err(VbVersionError::InvertedWindow)
        );
        // Inversion is checked before position: even an inverted
        // window that also sits above ours reports inversion.
        assert_eq!(
            negotiate_version_in(9, 2, 1, 1),
            Err(VbVersionError::InvertedWindow)
        );
    }

    #[test]
    fn version_no_overlap_needs_empty_our_window() {
        // With the frozen [1,1] window every valid disjoint peer
        // window classifies as below/above, so NoOverlap is reached
        // via an empty our-window through the explicit-window form.
        assert_eq!(
            negotiate_version_in(1, 1, 2, 1),
            Err(VbVersionError::NoOverlap)
        );
    }

    #[test]
    fn version_all_error_variants_reachable() {
        let errs = [
            negotiate_version(5, 3).unwrap_err(),
            negotiate_version(0, 0).unwrap_err(),
            negotiate_version(2, 2).unwrap_err(),
            negotiate_version_in(1, 1, 2, 1).unwrap_err(),
        ];
        assert!(errs.contains(&VbVersionError::InvertedWindow));
        assert!(errs.contains(&VbVersionError::PeerBelowMin));
        assert!(errs.contains(&VbVersionError::PeerAboveMax));
        assert!(errs.contains(&VbVersionError::NoOverlap));
    }

    #[test]
    fn version_is_const_evaluable() {
        const NEGO: Result<u16, VbVersionError> = negotiate_version(1, 1);
        assert_eq!(NEGO, Ok(1));
    }

    // ── Class routing ──

    #[test]
    fn route_routable_set_returns_handlers_and_ids() {
        assert_eq!(
            route_class_family(VB_CLASS_CTL, VB_FUNC_CLASS_NONE),
            Ok(VbHandler::Ctl)
        );
        assert_eq!(
            route_class_family(VB_CLASS_FUNC, VB_FUNC_CLASS_BLK),
            Ok(VbHandler::Blk)
        );
        assert_eq!(
            route_class_family(VB_CLASS_FUNC, VB_FUNC_CLASS_NET),
            Ok(VbHandler::Net)
        );
        assert_eq!(VbHandler::Ctl.id(), VB_HANDLER_CTL);
        assert_eq!(VbHandler::Blk.id(), VB_HANDLER_BLK);
        assert_eq!(VbHandler::Net.id(), VB_HANDLER_NET);
        assert_ne!(VB_HANDLER_CTL, VB_HANDLER_BLK);
        assert_ne!(VB_HANDLER_CTL, VB_HANDLER_NET);
        assert_ne!(VB_HANDLER_BLK, VB_HANDLER_NET);
    }

    #[test]
    fn route_unknown_class_beats_everything() {
        assert_eq!(
            route_class_family(2, VB_FUNC_CLASS_BLK),
            Err(VbRouteError::UnknownClass)
        );
        assert_eq!(
            route_class_family(0xFFFF, VB_FUNC_CLASS_NONE),
            Err(VbRouteError::UnknownClass)
        );
        // Class is checked first: an unknown family under an unknown
        // class still reports the class.
        assert_eq!(
            route_class_family(0xFFFF, 0xFFFF),
            Err(VbRouteError::UnknownClass)
        );
    }

    #[test]
    fn route_unknown_family_beats_membership() {
        assert_eq!(
            route_class_family(VB_CLASS_FUNC, 3),
            Err(VbRouteError::UnknownFamily)
        );
        assert_eq!(
            route_class_family(VB_CLASS_FUNC, 0xFFFF),
            Err(VbRouteError::UnknownFamily)
        );
        // Family is checked before membership: an undefined family
        // under CTL reports the family, not the class mismatch.
        assert_eq!(
            route_class_family(VB_CLASS_CTL, 3),
            Err(VbRouteError::UnknownFamily)
        );
    }

    #[test]
    fn route_known_family_in_wrong_class_is_membership_error() {
        assert_eq!(
            route_class_family(VB_CLASS_CTL, VB_FUNC_CLASS_BLK),
            Err(VbRouteError::FamilyNotInClass)
        );
        assert_eq!(
            route_class_family(VB_CLASS_CTL, VB_FUNC_CLASS_NET),
            Err(VbRouteError::FamilyNotInClass)
        );
        assert_eq!(
            route_class_family(VB_CLASS_FUNC, VB_FUNC_CLASS_NONE),
            Err(VbRouteError::FamilyNotInClass)
        );
    }

    #[test]
    fn route_all_error_variants_reachable() {
        let errs = [
            route_class_family(7, VB_FUNC_CLASS_BLK).unwrap_err(),
            route_class_family(VB_CLASS_FUNC, 7).unwrap_err(),
            route_class_family(VB_CLASS_CTL, VB_FUNC_CLASS_BLK).unwrap_err(),
        ];
        assert!(errs.contains(&VbRouteError::UnknownClass));
        assert!(errs.contains(&VbRouteError::UnknownFamily));
        assert!(errs.contains(&VbRouteError::FamilyNotInClass));
    }

    #[test]
    fn route_cross_product_is_exactly_the_routable_set() {
        let classes = [VB_CLASS_CTL, VB_CLASS_FUNC, 2, 0xFFFF];
        let families = [
            VB_FUNC_CLASS_NONE,
            VB_FUNC_CLASS_BLK,
            VB_FUNC_CLASS_NET,
            3,
            0xFFFF,
        ];
        let mut ok_count = 0u32;
        for class in classes {
            for family in families {
                match route_class_family(class, family) {
                    Ok(VbHandler::Ctl) => {
                        assert_eq!((class, family), (VB_CLASS_CTL, VB_FUNC_CLASS_NONE));
                        ok_count += 1;
                    }
                    Ok(VbHandler::Blk) => {
                        assert_eq!((class, family), (VB_CLASS_FUNC, VB_FUNC_CLASS_BLK));
                        ok_count += 1;
                    }
                    Ok(VbHandler::Net) => {
                        assert_eq!((class, family), (VB_CLASS_FUNC, VB_FUNC_CLASS_NET));
                        ok_count += 1;
                    }
                    Err(_) => {}
                }
            }
        }
        assert_eq!(ok_count, 3);
    }
}
