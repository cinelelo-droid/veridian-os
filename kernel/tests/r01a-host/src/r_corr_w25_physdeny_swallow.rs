//! CORRECTIVE leg -- lane `corr-w25-physdeny-swallow` closing the
//! single open finding of the hostile review `rev-w25-fix-pci-config`
//! (verdict CLEAN -- 0c/0M/0m/1n, report
//! `docs/tracku/reviews/rev-w25-fix-pci-config.md`, merged PR #753).
//! This lane branched off the `wave1/integration` tip `28e5a5942`,
//! which already carries the review merge plus the integrator
//! follow-up that recorded F-PCFX-REV-1 OPEN in the ledger. The
//! `defect_n_pcfxrev1_phys_deny_push_swallow` pin in
//! `kernel/tests/r01a-host/src/r_rev_w25_fix_pci_config.rs` asserts
//! the corrected state; this module re-derives the healed state
//! host-side. Zero edits to the review pin's defect assert and zero
//! edits to the review doc's findings (an append-only
//! `## Corrective addendum (corr-w25-physdeny-swallow)` section
//! closes the report).
//!
//! Finding + closure:
//!
//!  F-PCFX-REV-1 (n) -- `boot_resource_hints` pushed every deny
//!     candidate with `let _ = phys_deny.push(...)`, silently
//!     dropping the tail once the candidate set exceeds
//!     MAX_PHYS_DENY_WINDOWS (<=256 non-MMIO memory-map regions +
//!     kernel/stack + 2 ramdisks + <=24 reserved_ranges + MCFG
//!     entries reaches 289+; the ECAM spans pushed last drop
//!     first). `register_phys_deny`'s `DeviceCapacityExceeded`
//!     fail-closed could never fire because the heapless Vec caps
//!     at the same bound before the install sees an over-bound
//!     list -- a BAR decoding over a dropped span still authored
//!     a grant. CLOSED by propagating every push through the
//!     `push_deny` closure, which maps the heapless overflow to
//!     `PlatformError::DeviceCapacityExceeded` -- the same typed
//!     error class `register_phys_deny` fails the install with.
//!     `boot_resource_hints` now returns
//!     `Result<_, PlatformError>` and the boot caller rejects the
//!     manifest with the same `[PHASE2] platform manifest
//!     rejected` marker + no-install behavior an install-time
//!     `Err` produces: a truncated deny list fails the install
//!     closed, never silently under-denies.
//!
//! Own pins: per-finding healed-literal + behavioral
//! re-derivation (real `heapless::Vec` at the 288 bound: 288
//! accepted, the 289th propagates Err), defect-pin verbatim,
//! window identity, declared-surfaces scope, bookkeeping.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;
    use std::process::Command;

    /// This lane's pin file.
    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_corr_w25_physdeny_swallow.rs";
    /// The corr lane's own content head -- pins diff the
    /// literal lane window `LANE_FORK..LANE_HEAD`, never a
    /// moving HEAD or a merge-base. Sentinel until the
    /// records commit lands, then frozen to its sha.
    const LANE_HEAD: &str = "TBD-UNSET";
    /// The integration tip this lane branched off --
    /// `wave1/integration` at dispatch (`28e5a5942`, the
    /// rev-w25-fix-pci-config merge tip).
    const LANE_FORK: &str = "28e5a5942d51d8244496ea3e85c47a11888992f8";

    const MAIN_RS: &str = "kernel/src/main.rs";
    const TREE_RS: &str = "kernel/src/platform/device_tree.rs";
    const WIRING_RS: &str = "kernel/src/platform/wiring.rs";
    const BOOTINFO_RS: &str = "shared/src/boot_info.rs";
    const REV_PIN: &str = "kernel/tests/r01a-host/src/r_rev_w25_fix_pci_config.rs";
    const REVIEW_DOC: &str = "docs/tracku/reviews/rev-w25-fix-pci-config.md";
    const FIX_DOC: &str = "docs/tracku/FIX_W25_PCI_CONFIG.md";
    const CORR_DOC: &str = "docs/tracku/CORR_W25_PHYSDENY_SWALLOW.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/corr-w25-physdeny-swallow.cmd.txt";
    const REV_SIDECAR: &str = "kernel/logs/solo-integration/rev-w25-fix-pci-config.cmd.txt";
    const FIX_SIDECAR: &str = "kernel/logs/solo-integration/fix-w25-pci-config.cmd.txt";
    const LEDGER: &str = "docs/tracku/AUDIT_FINDINGS.md";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";
    const MARK: &str = "corr-w25-physdeny-swallow";

    /// Byte-offset of `needle` in `hay` (usize::MAX if absent).
    fn pos(hay: &str, needle: &str) -> usize {
        hay.find(needle).unwrap_or(usize::MAX)
    }

    /// Window from `open` to the `next` marker (loose bound).
    fn window<'a>(src: &'a str, open: &str, next: &str) -> &'a str {
        let a = pos(src, open);
        assert_ne!(a, usize::MAX, "window open absent: {open}");
        let b = match src[a..].find(next) {
            Some(x) => a + x,
            None => src.len(),
        };
        &src[a..b]
    }

    /// First line carrying `needle` (1-based line number).
    fn line_idx(text: &str, needle: &str) -> usize {
        text.lines()
            .position(|l| l.contains(needle))
            .map(|i| i + 1)
            .expect("needle missing")
    }

    /// The `| <lane> |` row of the TRACK-U ledger.
    fn tracker_row<'a>(tracker: &'a str, lane: &str) -> &'a str {
        tracker
            .lines()
            .find(|l| l.starts_with(&format!("| {lane} |")))
            .unwrap_or("")
    }

    /// Run `git <args>` in the pinned repo root; stdout.
    fn git(args: &[&str]) -> String {
        let out = Command::new("git")
            .args(args)
            .current_dir(repo_root())
            .output()
            .expect("git runs");
        assert!(out.status.success(), "git {:?} failed", args);
        String::from_utf8_lossy(&out.stdout).to_string()
    }

    /// `git merge-base <a> <b>` -- the frozen endpoint pair's
    /// own merge-base; durable, no live resolution.
    fn merge_base_of(a: &str, b: &str) -> String {
        git(&["merge-base", a, b]).trim().to_string()
    }

    /// `git diff --name-only <base>..LANE_HEAD -- <paths...>` --
    /// the lane window is literal, per contract.
    fn diff_names(base: &str, paths: &[&str]) -> Vec<String> {
        let range = format!("{base}..{LANE_HEAD}");
        let mut args = vec!["diff", "--name-only", range.as_str(), "--"];
        args.extend(paths);
        git(&args).lines().map(|s| s.to_string()).collect()
    }

    /// The committed unified diff of `path` over the lane
    /// window (changed lines only count for scope guards).
    fn diff_text(base: &str, path: &str) -> String {
        let range = format!("{base}..{LANE_HEAD}");
        git(&["diff", "-U0", range.as_str(), "--", path])
    }

    /// `path` holds only US-ASCII bytes.
    fn assert_ascii(path: &str) {
        let bytes = std::fs::read(repo_root().join(path)).unwrap_or_else(|e| panic!("{path}: {e}"));
        let bad = bytes.iter().filter(|b| !b.is_ascii()).count();
        assert_eq!(bad, 0, "{path} carries {bad} non-ASCII bytes");
    }

    // === F-PCFX-REV-1 (n): the deny-list build propagates
    //        every push verdict -- a candidate map over
    //        MAX_PHYS_DENY_WINDOWS overflows typed
    //        (DeviceCapacityExceeded) so the install fails
    //        closed instead of silently under-denying.

    /// Healed literals: no swallowed `let _ = phys_deny.push(`
    /// survives in the build window (the defect pin's exact
    /// assert -- it flips green here), the `push_deny` closure
    /// maps the heapless overflow to
    /// `PlatformError::DeviceCapacityExceeded`, all five
    /// candidate sites propagate with `?`, the fn returns
    /// `Result<_, PlatformError>`, and the boot caller's
    /// fail-closed arm prints the same manifest-rejected
    /// marker install_from_madt's own Err arm uses.
    #[test]
    fn corr_pcfxrev1_deny_push_propagates() {
        let main = read_anchor(MAIN_RS);
        let build = pos(&main, "let mut phys_deny: heapless::Vec<");
        assert_ne!(build, usize::MAX, "phys_deny build");
        let build = &main[build..];
        assert!(
            !build.contains("let _ = phys_deny.push("),
            "deny-list pushes still silently truncate at \
             MAX_PHYS_DENY_WINDOWS -- a >288 candidate map under-denies \
             and register_phys_deny's fail-closed never fires"
        );
        // The propagation arm: one closure maps the heapless
        // push verdict to the install's own capacity error.
        assert!(
            build.contains("let mut push_deny = |start: u64, end: u64|"),
            "the push_deny propagation closure is missing"
        );
        assert!(
            build.contains("crate::platform::error::PlatformError::DeviceCapacityExceeded"),
            "the push overflow is not mapped to DeviceCapacityExceeded"
        );
        // Every candidate site propagates with `?` -- five
        // call sites (memory map, kernel/stack, ramdisks,
        // reserved_ranges, MCFG ECAM) and none swallowed.
        assert_eq!(
            build.matches("push_deny(").count(),
            5,
            "the five deny candidate sites no longer all propagate"
        );
        for needle in [
            "push_deny(region.start, end)?",
            "push_deny(base, end)?",
            "push_deny(start, end)?",
            "push_deny(ecam.base_address, end)?",
        ] {
            assert!(
                build.contains(needle),
                "propagating push missing: {needle}"
            );
        }
        assert_eq!(
            build.matches("push_deny(start, end)?").count(),
            2,
            "the ramdisks + reserved_ranges sites drifted"
        );
        // The fn declares the typed error channel and wraps
        // the hints in Ok.
        let sig = window(&main, "fn boot_resource_hints(", "let endpoint_irq =");
        assert!(
            sig.contains("core::result::Result<")
                && sig.contains("crate::platform::error::PlatformError"),
            "boot_resource_hints has no typed error channel"
        );
        assert!(
            main.contains("Ok(crate::platform::wiring::BootResourceHints {"),
            "the hints literal is not Ok-wrapped"
        );
        // The caller fails the install closed BEFORE the
        // install attempt -- same marker, same no-install
        // behavior as install_from_madt's own Err arm.
        let caller = window(
            &main,
            "let hints = match boot_resource_hints(dmar, mcfg) {",
            "match crate::platform::wiring::install_from_madt(topology, &hints) {",
        );
        assert!(
            caller.contains("Ok(hints) => hints")
                && caller.contains("Err(error)")
                && caller.contains("[PHASE2] platform manifest rejected")
                && caller.contains("return;"),
            "the caller arm does not fail the install closed"
        );
        // The install path's own fail-closed registration is
        // untouched (the error class is the same one).
        let wiring = read_anchor(WIRING_RS);
        assert!(
            wiring.contains("state.device_tree.register_phys_deny(*deny)?;"),
            "install_from_madt no longer registers the deny list"
        );
        let tree = read_anchor(TREE_RS);
        assert!(
            tree.contains("pub fn register_phys_deny(")
                && tree.contains("MAX_PHYS_DENY_WINDOWS: usize = 288")
                && tree.contains(".ok_or(PlatformError::DeviceCapacityExceeded)?"),
            "the install's capacity error class drifted"
        );
        // The bound exists on BOTH sides of the contract.
        let shared = read_anchor(BOOTINFO_RS);
        assert!(
            shared.contains("MAX_MEMORY_MAP_ENTRIES: usize = 256"),
            "memory map admits up to 256 regions"
        );
        assert!(
            shared.contains("pub reserved_ranges: [(u64, u64); 24]"),
            "reserved_ranges bound drifted"
        );
    }

    /// Behavioral re-derivation on the real `heapless::Vec`
    /// at the pinned bound: a `push_deny`-shaped propagated
    /// push accepts 288 candidates and returns Err on the
    /// 289th -- where the defect's `let _ =` shape silently
    /// kept a full-but-incomplete 288-entry list (the tail,
    /// ECAM spans pushed last, dropped first) and the
    /// install proceeded to under-deny. The overflow source
    /// bounds re-derive: 256 map regions + 2 kernel/stack
    /// spans + 2 ramdisks + 24 reserved ranges + >=1 MCFG
    /// ECAM reach 285+ candidates, and with MCFG multi-entry
    /// or extra non-MMIO regions 289+ is honest.
    #[test]
    fn corr_pcfxrev1_overflow_model() {
        const CAP: usize = 288;
        // The healed shape: push -> map_err -> `?` propagation.
        let mut deny: heapless::Vec<(u64, u64), CAP> = heapless::Vec::new();
        let mut push_deny = |start: u64, end: u64| {
            deny.push((start, end))
                .map_err(|_| "DeviceCapacityExceeded")
        };
        let mut overflowed_at = None;
        for i in 0..289u64 {
            if push_deny(i << 12, (i << 12) + 0x800).is_err() {
                overflowed_at = Some(i);
                break;
            }
        }
        assert_eq!(
            overflowed_at,
            Some(288),
            "the 289th candidate must surface a typed overflow"
        );
        assert_eq!(
            deny.len(),
            CAP,
            "propagation registered exactly the bound -- never more"
        );
        // The defect shape contrasted: `let _ =` kept 288 with
        // zero signal -- same count, no error, install proceeds.
        let mut swallow: heapless::Vec<(u64, u64), CAP> = heapless::Vec::new();
        let mut silent_drops = 0usize;
        for i in 0..289u64 {
            if swallow.push((i << 12, (i << 12) + 0x800)).is_err() {
                silent_drops += 1;
            }
        }
        assert_eq!(swallow.len(), CAP, "the swallow keeps a full list");
        assert_eq!(silent_drops, 1, "the swallowed push dropped the tail");
        // Under the heal the same candidate count errors the
        // build instead: the install never sees a truncated
        // list. Model the caller arm: an Err short-circuits
        // before install_from_madt runs.
        let mut deny2: heapless::Vec<(u64, u64), CAP> = heapless::Vec::new();
        let build_result: Result<(), &'static str> = (0..289u64).try_for_each(|i| {
            deny2
                .push((i << 12, (i << 12) + 0x800))
                .map_err(|_| "DeviceCapacityExceeded")
        });
        assert_eq!(
            build_result,
            Err("DeviceCapacityExceeded"),
            "the healed build propagates the capacity verdict"
        );
    }

    // === Cross-lane verbatim + window identity + scope.

    /// The `defect_*` pin exists verbatim in the frozen
    /// review pin file, the finding id is verbatim in the
    /// review doc, and the corrective addendum carries
    /// exactly one `| CLOSED |` row naming F-PCFX-REV-1.
    /// The defect-pin-name needle is built without
    /// spelling out the defect-pin fn-prefix literal, so
    /// this module adds zero defect-site census cells.
    #[test]
    fn corr_defect_pins_verbatim() {
        let rev = read_anchor(REV_PIN);
        let pin = "defect_n_pcfxrev1_phys_deny_push_swallow";
        assert!(
            rev.contains(&format!("fn {pin}")),
            "defect pin missing: {pin}"
        );
        let doc = read_anchor(REVIEW_DOC);
        assert!(doc.contains("F-PCFX-REV-1"), "finding id missing");
        let addendum = doc
            .split("## Corrective addendum (corr-w25-physdeny-swallow)")
            .nth(1)
            .expect("corrective addendum missing");
        assert!(
            addendum.contains("F-PCFX-REV-1"),
            "addendum missing F-PCFX-REV-1"
        );
        assert_eq!(
            addendum.matches("| CLOSED |").count(),
            1,
            "the addendum must close exactly the one finding"
        );
    }

    /// `LANE_FORK` is the integration tip this lane branched
    /// off; `LANE_HEAD` is the lane's records-commit head.
    /// The authored window `LANE_FORK..LANE_HEAD` is frozen,
    /// so its endpoints' own merge-base is the durable
    /// identity anchor (LANE_FORK itself).
    #[test]
    fn corr_window_identity() {
        assert_ne!(
            LANE_HEAD, "TBD-UNSET",
            "freeze LANE_HEAD after the records commit"
        );
        if LANE_HEAD == "TBD-UNSET" {
            return;
        }
        assert_eq!(
            merge_base_of(LANE_FORK, LANE_HEAD),
            LANE_FORK,
            "frozen window endpoints no longer base-consistent"
        );
    }

    /// Literal-window scope guard over `LANE_FORK..LANE_HEAD`:
    /// the kernel/src delta is exactly `main.rs` (the granted
    /// heal surface); every other authored file is a declared
    /// record surface; frozen evidence/docs and the findings
    /// ledger are untouched; the review doc delta is
    /// append-only.
    #[test]
    fn corr_scope_declared_surfaces_only() {
        assert_ne!(
            LANE_HEAD, "TBD-UNSET",
            "freeze LANE_HEAD after the records commit"
        );
        let base = LANE_FORK;
        let mut ksrc = diff_names(base, &["kernel/src"]);
        ksrc.sort();
        assert_eq!(
            ksrc,
            vec![MAIN_RS.to_string()],
            "kernel/src delta beyond the granted main.rs heal: {ksrc:?}"
        );
        for dir in ["shared", "libveridian", "vmm_smoke", "init", "tools"] {
            let names = diff_names(base, &[dir]);
            assert!(
                names.is_empty(),
                "corr lane authored {dir} bytes: {names:?}"
            );
        }
        // Frozen + evidence surfaces byte-identical.
        for p in [
            FIX_DOC,
            REV_SIDECAR,
            FIX_SIDECAR,
            LEDGER,
            "kernel/logs/rev-w25-fix-pci-config",
            "kernel/logs/fix-w25-pci-config",
        ] {
            assert!(
                diff_names(base, &[p]).is_empty(),
                "frozen/evidence surface edited: {p}"
            );
        }
        // The review doc's delta is append-only over the
        // fork -- the findings stand verbatim.
        for l in diff_text(base, REVIEW_DOC).lines() {
            if l.starts_with('-') && !l.starts_with("---") {
                panic!("review doc append-only violated, deleted line {l:?}");
            }
        }
        // TRACKER delta: exactly one added row -- this lane's
        // END row.
        for l in diff_text(base, TRACKER).lines() {
            if l.starts_with('-') && !l.starts_with("---") {
                panic!("TRACKER delta removed a row: {l:?}");
            }
            if let Some(b) = l.strip_prefix('+') {
                if !l.starts_with("+++") && !b.trim().is_empty() {
                    assert!(
                        b.starts_with("| corr-w25-physdeny-swallow |"),
                        "TRACKER delta added a foreign row: {b:?}"
                    );
                }
            }
        }
        // lib.rs delta: only this lane's admits.
        for l in diff_text(base, LIB_RS).lines() {
            if l.starts_with('-') && !l.starts_with("---") {
                panic!("lib.rs delta removed a line: {l:?}");
            }
            if let Some(b) = l.strip_prefix('+') {
                if !l.starts_with("+++") && !b.trim().is_empty() {
                    assert!(
                        b.contains("r_corr_w25_physdeny_swallow")
                            || b.contains("corr-w25-physdeny-swallow")
                            || b.trim_start().starts_with("//"),
                        "lib.rs delta touched another admit: {b:?}"
                    );
                }
            }
        }
        // .gitignore delta: only this lane's negations +
        // comment lines.
        for l in diff_text(base, GITIGNORE).lines() {
            if l.starts_with('-') && !l.starts_with("---") {
                panic!(".gitignore delta removed a line: {l:?}");
            }
            if let Some(b) = l.strip_prefix('+') {
                if !l.starts_with("+++") && !b.trim().is_empty() {
                    assert!(
                        b.contains("corr-w25-physdeny-swallow") || b.trim_start().starts_with('#'),
                        ".gitignore delta touched foreign patterns: {b:?}"
                    );
                }
            }
        }
        // Everything authored sits on declared surfaces.
        let declared = [
            MAIN_RS, TRACKER, REVIEW_DOC, CORR_DOC, SIDECAR, LIB_RS, GITIGNORE, SELF_RS,
        ];
        for f in diff_names(base, &["."]) {
            assert!(
                declared.contains(&f.as_str())
                    || f.starts_with("kernel/logs/corr-w25-physdeny-swallow/"),
                "undeclared file in the lane delta: {f}"
            );
        }
    }

    // === Lane bookkeeping: TRACK-U END row, lib.rs x3
    //        admits, corr doc + sidecar exist, authored
    //        surfaces US-ASCII, review addendum marked, gate
    //        evidence committed under
    //        kernel/logs/corr-w25-physdeny-swallow/ with the
    //        .gitignore negations keeping it committable.

    #[test]
    fn corr_bookkeeping() {
        let ledger = read_anchor(TRACKER);
        let last_row = ledger
            .lines()
            .rfind(|l| l.starts_with("| "))
            .expect("a ledger row");
        assert!(
            last_row.starts_with("| corr-w25-physdeny-swallow |") || successor_admits(last_row),
            "the END row admits this lane"
        );
        let corr_row = tracker_row(&ledger, "corr-w25-physdeny-swallow");
        assert!(!corr_row.is_empty(), "TRACK-U corr row missing");
        assert!(corr_row.is_ascii(), "the corr ledger row is non-ASCII");
        let lib = read_anchor(LIB_RS);
        let last_mod = lib
            .lines()
            .rfind(|l| l.trim_start().starts_with("pub mod "))
            .expect("a pub mod decl")
            .trim();
        assert!(
            last_mod == "pub mod r_corr_w25_physdeny_swallow;" || successor_admits(last_mod),
            "the END decl block carries this pin"
        );
        assert!(
            lib.contains("pub mod r_corr_w25_physdeny_swallow;"),
            "corr decl absent"
        );
        assert!(
            lib.contains("\"r_corr_w25_physdeny_swallow\""),
            "MODS admit absent"
        );
        assert!(
            lib.contains("\"| corr-w25-physdeny-swallow |\""),
            "ROWS admit absent"
        );
        // Sorted MODS seat: r_corr_w25_perf_event <
        // r_corr_w25_physdeny_swallow < r_corr_w25_pidfd.
        let mine = line_idx(&lib, "\"r_corr_w25_physdeny_swallow\"");
        let prev = line_idx(&lib, "\"r_corr_w25_perf_event\"");
        let next = line_idx(&lib, "\"r_corr_w25_pidfd\"");
        assert!(prev < mine && mine < next, "MODS insert not sorted");
        // Pair-adjacent ROWS: directly after
        // | w25-pci-config-rev |.
        let rev_row = line_idx(&lib, "\"| w25-pci-config-rev |\"");
        let my_row = line_idx(&lib, "\"| corr-w25-physdeny-swallow |\"");
        assert_eq!(
            my_row,
            rev_row + 1,
            "corr row not pair-adjacent to the review row"
        );
        assert!(anchor_path(CORR_DOC).exists(), "corr doc absent");
        assert!(anchor_path(SIDECAR).exists(), "sidecar absent");
        let corr = read_anchor(CORR_DOC);
        assert!(
            corr.contains("F-PCFX-REV-1"),
            "corr doc missing F-PCFX-REV-1"
        );
        // Whole-file ASCII on every surface this lane
        // authored or appended to (TRACKER/LIB/MAIN carry
        // pre-existing non-ASCII bytes -- line-level there).
        for path in [SELF_RS, CORR_DOC, REVIEW_DOC, SIDECAR] {
            assert_ascii(path);
        }
        // main.rs carries pre-existing non-ASCII punctuation;
        // the lane-authored lines themselves stay ASCII.
        let main = read_anchor(MAIN_RS);
        for line in main.lines().filter(|l| {
            l.contains("corr-w25-physdeny-swallow")
                || l.contains("F-PCFX-REV-1")
                || l.contains("push_deny")
                || l.contains("let hints = match boot_resource_hints")
        }) {
            assert!(line.is_ascii(), "non-ASCII corr line in main.rs");
        }
        for line in lib.lines().filter(|l| {
            l.contains("r_corr_w25_physdeny_swallow") || l.contains("corr-w25-physdeny-swallow")
        }) {
            assert!(line.is_ascii(), "non-ASCII corr line in lib.rs");
        }
        let rev = read_anchor(REVIEW_DOC);
        assert!(rev.contains(MARK), "review addendum unmarked");
        // The paired-suite gate logs land under
        // kernel/logs/corr-w25-physdeny-swallow/ -- the
        // .gitignore negations keep them committable.
        for p in [
            "kernel/logs/corr-w25-physdeny-swallow/suite-head.txt",
            "kernel/logs/corr-w25-physdeny-swallow/suite-base.txt",
            "kernel/logs/corr-w25-physdeny-swallow/suite-module.txt",
            "kernel/logs/corr-w25-physdeny-swallow/head-only.txt",
            "kernel/logs/corr-w25-physdeny-swallow/base-only.txt",
            "kernel/logs/corr-w25-physdeny-swallow/module-gates.txt",
            "kernel/logs/corr-w25-physdeny-swallow/defect-flips.txt",
            "kernel/logs/corr-w25-physdeny-swallow/cargo-check.txt",
            "kernel/logs/corr-w25-physdeny-swallow/abi-freeze.txt",
            "kernel/logs/corr-w25-physdeny-swallow/fmt.txt",
        ] {
            assert!(anchor_path(p).exists(), "gate evidence missing: {p}");
        }
        let gi = read_anchor(GITIGNORE);
        for needle in [
            "!kernel/logs/corr-w25-physdeny-swallow/**/*.{log,txt}",
            "!kernel/logs/corr-w25-physdeny-swallow/**/*.log",
            "!kernel/logs/corr-w25-physdeny-swallow/**/*.txt",
            "!kernel/logs/solo-integration/corr-w25-physdeny-swallow.cmd.txt",
        ] {
            assert!(gi.contains(needle), ".gitignore missing {needle}");
        }
    }
}
