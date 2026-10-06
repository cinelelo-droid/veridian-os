//! EXT-CAP-RIGHTS: production-executed CNode composition and rights algebra.
#[cfg(test)]
#[path = "../../../../vmm_smoke/src/cap_rights.rs"]
mod carrier;
#[cfg(test)]
#[path = "pm_tests/cap_rights_dispatch.rs"]
mod dispatch;
#[cfg(test)]
#[path = "pm_tests/cap_rights_graph_products.rs"]
mod products;

#[cfg(test)]
mod tests {
    use super::products;
    use std::{fs, path::PathBuf};
    fn root() -> PathBuf {
        std::env::var_os("R01A_HOST_REPO_ROOT")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../.."))
    }
    fn source(path: &str) -> String {
        fs::read_to_string(root().join(path)).unwrap()
    }
    fn item<'a>(s: &'a str, needle: &str) -> &'a str {
        let start = s
            .find(needle)
            .unwrap_or_else(|| panic!("missing production item {needle}"));
        let brace = start + s[start..].find('{').unwrap();
        let mut depth = 0;
        for (i, c) in s[brace..].char_indices() {
            depth += i32::from(c == '{') - i32::from(c == '}');
            if depth == 0 {
                return &s[start..brace + i + 1];
            }
        }
        panic!("unclosed item {needle}");
    }
    fn body_identity() {
        let pairs = [
            (
                "kernel/src/cap/capability.rs",
                include_str!("../../../src/cap/capability.rs"),
                vec!["impl CapRights {", "impl Capability {"],
            ),
            (
                "kernel/src/cap/cdt.rs",
                include_str!("../../../src/cap/cdt.rs"),
                vec!["impl CapDerivationTree {"],
            ),
            (
                "kernel/src/cap/space.rs",
                include_str!("../../../src/cap/space.rs"),
                vec![
                    "pub(crate) fn lookup_slot_cap(",
                    "fn insert_cap_slot(",
                    "fn resolve_source_grantable(",
                    "fn resolve_dest_cnode(",
                    "fn cap_names_live_object(",
                    "fn cap_edge_valid(",
                    "pub(crate) fn cap_usable(",
                    "fn derive_cdt_node(",
                    "pub(crate) fn copy_cap_to_cnode_slot(",
                    "pub(crate) fn mint_cap_to_cnode_slot(",
                    "pub(crate) fn revoke_cap_in_slot(",
                    "pub fn copy_cap_to_cnode_slot(",
                    "pub fn mint_cap_to_cnode_slot(",
                    "pub fn revoke_cap_in_slot(",
                ],
            ),
            (
                "kernel/src/cap/transfer_policy.rs",
                include_str!("../../../src/cap/transfer_policy.rs"),
                vec!["pub fn destination_cnode_allows_insert("],
            ),
        ];
        let lib = source("kernel/tests/r01a-host/src/lib.rs");
        for (path, compiled, needles) in pairs {
            let current = source(path);
            // These complete production modules are directly mounted with
            // #[path], not replaced by a harness implementation. include_str
            // captures that same compiler input; extraction is exact UTF-8.
            assert_eq!(
                compiled, current,
                "compiler/current production mismatch: {path}"
            );
            for needle in needles {
                assert_eq!(item(compiled, needle), item(&current, needle));
            }
            assert!(lib.contains(&format!(
                "src/{}\"]",
                path.strip_prefix("kernel/src/").unwrap()
            )));
        }
        let projected = include_str!("pm_tests/cap_rights_dispatch.rs");
        let syscall = source("kernel/src/syscall/mod.rs");
        for needle in [
            "SYS_CNODE_COPY => {",
            "SYS_CNODE_MINT => {",
            "let result = match crate::cap::space::revoke_cap_in_slot(",
        ] {
            assert_eq!(
                item(projected, needle),
                item(&syscall, needle),
                "edited dispatch extraction {needle}"
            );
        }
        let helper = source("kernel/src/syscall/helpers.rs");
        assert_eq!(
            item(projected, "pub(super) fn current_cspace_root("),
            item(&helper, "pub(super) fn current_cspace_root(")
        );
        assert_eq!(
            include_str!("../../../../vmm_smoke/src/cap_rights.rs"),
            source("vmm_smoke/src/cap_rights.rs")
        );
    }
    fn green() {
        body_identity();
        let p = products::products();
        for c in [&p.algebra, &p.composition, &p.epoch] {
            assert!(c.states > 0 && c.transitions > 0);
            assert_eq!(
                c.violations, 0,
                "production graph refutation; preserve shortest witness and stop if kernel-scoped"
            );
            assert_eq!(c.progress_failures, 0);
        }
        assert_eq!(
            (p.algebra.states, p.algebra.transitions, p.algebra.terminal),
            (470, 3810, 194)
        );
        assert_eq!(
            (
                p.composition.states,
                p.composition.transitions,
                p.composition.terminal
            ),
            (16768, 16736, 15296)
        );
        assert_eq!((p.composition.resets, p.composition.rejects), (800, 13888));
        assert_eq!(
            (p.epoch.states, p.epoch.transitions, p.epoch.terminal),
            (7, 6, 1)
        );
    }
    #[test]
    fn i1_rights_monotonicity() {
        green();
    }
    #[test]
    fn i2_revocation_totality() {
        green();
    }
    #[test]
    fn i3_no_rights_laundering() {
        green();
    }
    #[test]
    fn i4_door_checks_precede_mutation() {
        green();
        let s = source("kernel/src/cap/space.rs");
        for n in [
            "pub(crate) fn copy_cap_to_cnode_slot(",
            "pub(crate) fn mint_cap_to_cnode_slot(",
        ] {
            let b = item(&s, n);
            for gate in ["resolve_source_grantable", "resolve_dest_cnode"] {
                assert!(b.find(gate).unwrap() < b.find("derive_cdt_node").unwrap());
                assert!(b.find(gate).unwrap() < b.find("insert_cap_slot").unwrap());
            }
        }
        assert!(
            item(&s, "fn resolve_source_grantable(")
                .contains("source_cap.has_right(CapRights::GRANT)")
        );
        assert!(item(&s, "fn resolve_dest_cnode(").contains("destination_cnode_allows_insert"));
    }
    #[test]
    fn i5_cspace_isolation_until_explicit_grant() {
        green();
    }
    #[test]
    fn i6_identical_state_and_call_are_deterministic() {
        green();
    }
    #[test]
    fn production_vmm_carrier_emits_after_nine_checked_calls() {
        green();
        assert_eq!(products::products().carrier_calls, 9);
        let s = source("vmm_smoke/src/linux_leg.rs");
        assert!(s.contains("if guest_bytes == 1 {\n                                        crate::cap_rights::run();"));
        let b = source("vmm_smoke/src/cap_rights.rs");
        assert!(b.contains("pub const SOURCE: u64 = 200;"));
        assert!(b.find("door.mark(").unwrap() > b.find("if !(checked && revoked)").unwrap());
        let loader = source("init/src/loader.rs");
        assert!(loader.contains("window_slot: 200,"));
        assert!(
            loader
                .contains("cnode_move(PAYLOAD_WINDOW_PARK, spec.cnode_slot, payload.window_slot)")
        );
        assert!(
            loader.contains("retype_cnode_from_into(spec.untyped_source, PAYLOAD_WINDOW_PARK, 12)")
        );
    }
    #[test]
    fn bookkeeping_uses_successor_admit_hatch() {
        let lib = source("kernel/tests/r01a-host/src/lib.rs");
        assert!(lib.contains("\"r_ext_cap_rights\","));
        assert!(lib.contains("\"| ext-cap-rights |\","));
        let last = lib
            .lines()
            .rev()
            .find(|l| l.starts_with("pub mod "))
            .unwrap();
        // heal (integrator): keep the `pub mod ` prefix so the
        // hatch's MODS-admission path sees the declared form; the
        // ppoll END append moved the last decl off this lane's own.
        let label = last.trim_end_matches(';');
        assert!(
            label == "pub mod r_ext_cap_rights"
                || crate::successor_admits(label)
        );
        let tracker = source("TRACK-U-NATIVE-USERLAND.md");
        assert!(tracker.lines().any(|l| l.starts_with("| ext-cap-rights |")));
        let last = tracker.lines().rev().find(|l| l.starts_with('|')).unwrap();
        let row = format!("| {} |", last.split('|').nth(1).unwrap().trim());
        assert!(row == "| ext-cap-rights |" || crate::successor_admits(&row));
        let ignore = source(".gitignore");
        for n in [
            "!kernel/logs/ext-cap-rights/**/*.log",
            "!kernel/logs/ext-cap-rights/**/*.txt",
        ] {
            assert!(ignore.contains(n));
        }
    }
}
