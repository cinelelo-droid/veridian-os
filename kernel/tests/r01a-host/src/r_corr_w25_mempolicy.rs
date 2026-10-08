//! CORRECTIVE leg -- lane `corr-w25-mempolicy` closing the
//! five findings of the hostile review `rev-w25-mempolicy`
//! (verdict REVISE -- 0C/0M/0m/5nn, report
//! `docs/tracku/reviews/w25-mempolicy.md`; the review
//! merged at `755ac52c9` onto `origin/wave1/integration`
//! and this lane branched off that tip). The five
//! `defect_F_w25mp_rev{1..5}_*` pins in
//! `kernel/tests/r01a-host/src/r_rev_w25_mempolicy.rs`
//! assert the corrected states; the closures land with
//! zero edits to the review pin file and zero edits to
//! the review doc's findings (an append-only
//! `## Corrective addendum (corr-w25-mempolicy)` section
//! closes the report).
//!
//! Findings + closures:
//!  F-W25MP-REV-1 -- guest-kernel identity falsified two
//!      contradictory ways on four surfaces: the doc x2 +
//!      sidecar claimed "Alpine 7.1.13" while init.c + the
//!      probe log x2 claimed "buildroot 7.1.13"; the wire's
//!      committed-payload uname is `6.6.14-0-virt
//!      #1-Alpine`. CLOSED: all four surfaces now name the
//!      committed Alpine 6.6.14-0-virt payload.
//!  F-W25MP-REV-2 -- ~17 of the 43 stage narratives in the
//!      doc (echoed by the sidecar and TRACK-U) described
//!      stages that are not what the committed persona
//!      runs. CLOSED: doc + sidecar + the TRACK-U impl row
//!      now narrate the true verdicts (`gnz` maxnode=1
//!      zero-bit window, `gpu` unmapped -EFAULT, `gpx`
//!      over-bound maxnode, `gpe` faulting nodemask, `spi`
//!      PREFERRED, `sil` INTERLEAVE, `sbl` NULL-mask,
//!      `mb0` DEFAULT clear, `mny` PREFERRED_MANY{node0},
//!      `ml0` len-0 no-op, `mbs` MF_STRICT unmapped, `mem`
//!      mode 6, `mfl` internal flag bit 8, `mmv`
//!      MOVE|STRICT own-mm, `mef` nodemask fault).
//!  F-W25MP-REV-3 -- the impl row `| w25-mempolicy |` sat
//!      inside the memfd-seal impl->rev->corr trio in ROWS.
//!      CLOSED: the mempolicy family's own impl->rev->corr
//!      block seats after the seal trio, pair-adjacent.
//!  F-W25MP-REV-4 -- uart.h claimed "(>= 5 is -EINVAL)"
//!      while its own header defines MPOL_PREFERRED_MANY=5
//!      and MPOL_MAX=6. CLOSED: the bound prose now reads
//!      ">= MPOL_MAX=6 is -EINVAL".
//!  F-W25MP-REV-5 -- init.c's mbd ok-expression never
//!      asserted the BIND policy readback (`w25mp_pol` was
//!      overwritten by the F_NODE call before capture) and
//!      "MPOL_MF_LAZY" misnamed bit 8; TRACK-U claimed
//!      "+65/-0" where numstat measures +63/-0. CLOSED:
//!      `long pv = w25mp_pol` is captured between the
//!      F_ADDR and F_NODE readbacks and the ok-expression
//!      asserts `pv == W25MP_MPOL_BIND`; the flag is
//!      described as kernel-internal bit 8 on every lane
//!      surface; TRACK-U reads +63/-0.
//!
//! Scope: the lane's falsified provenance/narrative
//! surfaces (lane doc + impl sidecar + init.c comments
//! and the mbd capture + host-probe.log prose + uart.h
//! bound prose + the TRACK-U impl row + the lib.rs ROWS
//! re-seat) plus the corr record surfaces. ZERO edits to
//! kernel/src/shared/libveridian/pm/vmm_smoke/init; zero
//! edits to the frozen impl pin (r_w25_mempolicy.rs) and
//! review pin (r_rev_w25_mempolicy.rs); zero edits to
//! the review doc's findings (append-only addendum).
//!
//! Corr doc `docs/tracku/CORR_W25_MEMPOLICY.md`; sidecar
//! `kernel/logs/solo-integration/corr-w25-mempolicy.cmd.txt`;
//! paired suite + gate logs `kernel/logs/corr-w25-mempolicy/`.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;
    use std::process::Command;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_corr_w25_mempolicy.rs";
    const REV_PIN: &str = "kernel/tests/r01a-host/src/r_rev_w25_mempolicy.rs";
    const REVIEW_DOC: &str = "docs/tracku/reviews/w25-mempolicy.md";
    const CORR_DOC: &str = "docs/tracku/CORR_W25_MEMPOLICY.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/corr-w25-mempolicy.cmd.txt";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";
    const LANE_DOC: &str = "docs/tracku/W25_MEMPOLICY.md";
    const LANE_SIDECAR: &str = "kernel/logs/solo-integration/w25-mempolicy.cmd.txt";
    const INIT_C: &str = "tools/linux-guest/src/w25-mempolicy-init.c";
    const UART_H: &str = "tools/linux-guest/src/w25-mempolicy-uart.h";
    const PROBE: &str = "kernel/logs/w25-mempolicy/host-probe.log";
    const MARK: &str = "corr-w25-mempolicy";
    /// `git merge-base HEAD origin/wave1/integration`: the
    /// integration tip this lane lands on (the
    /// rev-w25-mempolicy merge itself).
    /// Re-aim (integrator, union): pinned to the union's
    /// immediate parent -- sched-attr + pkeys landed between
    /// dispatch and merge; re-anchored to the
    /// w25-heal-mechanical union fuse's P1 `686bc6b02`
    /// (the live integration tip at that merge -- the
    /// earlier anchors `b1cec22c6`/`ecefc4818`/`b0b3b029c`
    /// are intermediate history only), not the lane's
    /// dispatch base `755ac52c9`. The scope window still
    /// covers only this lane's content tip.
    const MERGE_BASE: &str = "686bc6b02eae6b69a51d6acd95427deadbd7def6" /* heal (integrator, merge-base-drift): b1cec22c6 -> 686bc6b02 -- the heal-mechanical lane's own re-anchor arrived stale (several merges landed while it was in flight); re-anchored to the live merge-base at this union. Prior heals preserved: ecefc4818 -> b1cec22c6 (w25-heal-mechanical, AMBIENT_RED L960) */;
    /// Re-aim (integrator, union): the scope/ASCII diff
    /// windows pin the lane's own commit range
    /// `BASE_SHA..LANE_HEAD` so union grafts landing later
    /// (sched-attr/pkeys merges) never enter the window --
    /// same class as the cfg8-fixes LANE_HEAD heal.
    const BASE_SHA: &str = "755ac52c901c1b75b3877d9391ad686c5946de1e";
    const LANE_HEAD: &str = "6fe467ea074af1d844aaabd03a015b86bbea6e58";

    /// The `| <lane> |` row of the TRACK-U ledger.
    fn tracker_row<'a>(tracker: &'a str, lane: &str) -> &'a str {
        tracker
            .lines()
            .find(|l| l.starts_with(&format!("| {lane} |")))
            .unwrap_or("")
    }

    /// `git merge-base HEAD origin/wave1/integration`.
    fn merge_base() -> String {
        let out = Command::new("git")
            .args(["merge-base", "HEAD", "origin/wave1/integration"])
            .current_dir(repo_root())
            .output()
            .expect("git merge-base runs");
        assert!(out.status.success(), "merge-base failed");
        String::from_utf8_lossy(&out.stdout).trim().to_string()
    }

    /// `git diff --name-only <range> -- <paths...>`; a plain
    /// sha means `<base>..HEAD`, a `a..b` string is used
    /// verbatim (the union-pinned lane window).
    fn diff_names(base: &str, paths: &[&str]) -> Vec<String> {
        let range = if base.contains("..") {
            base.to_string()
        } else {
            format!("{base}..HEAD")
        };
        let mut args = vec!["diff", "--name-only", range.as_str(), "--"];
        args.extend(paths);
        let out = Command::new("git")
            .args(&args)
            .current_dir(repo_root())
            .output()
            .expect("git diff runs");
        assert!(out.status.success(), "git diff failed");
        String::from_utf8_lossy(&out.stdout)
            .lines()
            .map(|s| s.to_string())
            .collect()
    }

    /// `git diff <range> -- <path>` (full text); same
    /// base-vs-range convention as `diff_names`.
    fn diff_text(base: &str, path: &str) -> String {
        let range = if base.contains("..") {
            base.to_string()
        } else {
            format!("{base}..HEAD")
        };
        let out = Command::new("git")
            .args(["diff", range.as_str(), "--", path])
            .current_dir(repo_root())
            .output()
            .expect("git diff runs");
        assert!(out.status.success(), "git diff failed");
        String::from_utf8_lossy(&out.stdout).to_string()
    }

    /// Changed-payload lines of a diff (`+`/`-` lines, no
    /// `+++`/`---` headers).
    fn diff_payload(diff: &str, sign: char) -> Vec<String> {
        diff.lines()
            .filter(|l| l.starts_with(sign) && !l.starts_with(&format!("{sign}{sign}{sign}")))
            .map(|l| l[1..].to_string())
            .collect()
    }

    // === F-W25MP-REV-1: guest-kernel provenance

    /// The four surfaces that claimed the wrong guest kernel
    /// (doc + impl sidecar said "Alpine 7.1.13", init.c +
    /// host-probe.log said "buildroot 7.1.13") now all name
    /// the committed Alpine 6.6.14-0-virt payload the wire
    /// actually booted.
    #[test]
    fn corr_rev1_guest_provenance_healed() {
        for (path, what) in [
            (LANE_DOC, "lane doc"),
            (LANE_SIDECAR, "impl sidecar"),
            (INIT_C, "init.c"),
            (PROBE, "host-probe.log"),
        ] {
            let text = read_anchor(path);
            assert!(
                text.contains("6.14-0-virt"),
                "F-W25MP-REV-1: {what} does not name the committed \
                 6.6.14-0-virt payload"
            );
            assert!(
                text.contains("Alpine"),
                "F-W25MP-REV-1: {what} lost the Alpine attribution"
            );
        }
    }

    // === F-W25MP-REV-2: the ~17 scrambled stage narratives

    /// The doc and impl sidecar now narrate the stages the
    /// committed persona actually runs -- the falsified
    /// phrasings are gone (the defect pin's own job) and the
    /// true verdicts stand in their place.
    #[test]
    fn corr_rev2_stage_narratives_healed() {
        let doc = read_anchor(LANE_DOC);
        for truth in [
            "`gpu` F_ADDR over unmapped space",
            "over-bound maxnode (1<<40",
            "a faulting\n  nodemask pointer",
            "maxnode=1 -- the zero-bit window",
            "`spi`\n  MPOL_PREFERRED{node0}",
            "`sil`\n  MPOL_INTERLEAVE{node0}",
            "`mb0` MPOL_DEFAULT clears",
            "`mny` MPOL_PREFERRED_MANY{node0}",
            "`ml0` len-0 no-op",
            "`mbs` MF_STRICT over an unmapped range",
            "`mem` mode 6 (>= MPOL_MAX)",
            "`mfl` kernel-internal flag",
            "bit 8 (1<<8)",
            "`mmv` MF_MOVE|MF_STRICT over the lane's",
            "`mef` nodemask-pointer fault",
        ] {
            assert!(
                doc.contains(truth),
                "F-W25MP-REV-2: doc missing true narrative {truth:?}"
            );
        }
        let sidecar = read_anchor(LANE_SIDECAR);
        for truth in [
            "`gpu` unmapped-addr -EFAULT",
            "`gpx` over-bound maxnode",
            "`gpe`\n  faulting nodemask",
            "`gnz` maxnode=1 zero-bit window",
            "`spi`\n  PREFERRED",
            "`sil` INTERLEAVE",
            "`mb0` DEFAULT\n  clear",
            "`mny` PREFERRED_MANY{node0}",
            "`ml0` len-0 no-op",
            "`mbs` MF_STRICT unmapped",
            "`mem`\n  mode-6",
            "`mfl` internal flag bit 8",
            "`mmv` MOVE|STRICT\n  own-mm",
            "`mef` nodemask fault",
        ] {
            assert!(
                sidecar.contains(truth),
                "F-W25MP-REV-2: sidecar missing true narrative {truth:?}"
            );
        }
        // The TRACK-U impl row echoes the true verdicts too.
        let ledger = read_anchor(TRACKER);
        let row = tracker_row(&ledger, "w25-mempolicy");
        for truth in [
            "`gpu` unmapped -EFAULT",
            "`gpx` over-bound maxnode",
            "`gpe` faulting nodemask",
            "`gnz` maxnode=1 zero-bit window",
            "`spi` PREFERRED/`sil` INTERLEAVE",
            "`mb0` DEFAULT clear",
            "`mny` PREFERRED_MANY{node0}",
            "`ml0` len-0 no-op",
            "`mbs` MF_STRICT unmapped",
            "`mem` mode-6",
            "`mfl` internal flag bit 8",
            "`mmv` MOVE|STRICT own-mm",
            "`mef` nodemask fault",
        ] {
            assert!(
                row.contains(truth),
                "F-W25MP-REV-2: TRACK-U impl row missing {truth:?}"
            );
        }
    }

    // === F-W25MP-REV-3: the ROWS re-seat

    /// The mempolicy family now seats as its own contiguous
    /// impl->rev->corr block after the memfd-seal trio:
    /// `| w25-mempolicy |` is no longer between
    /// `| w25-memfd-seal-rev |` and `| corr-w25-memfd-seal |`,
    /// and `| corr-w25-mempolicy |` is pair-adjacent to the
    /// review row.
    #[test]
    fn corr_rev3_rows_seat_healed() {
        let lib = read_anchor(LIB_RS);
        let idx = |needle: &str| {
            lib.lines()
                .position(|l| l.contains(needle))
                .unwrap_or_else(|| panic!("row missing: {needle}"))
        };
        let seal_rev = idx("\"| w25-memfd-seal-rev |\"");
        let corr_seal = idx("\"| corr-w25-memfd-seal |\"");
        let mp_impl = idx("\"| w25-mempolicy |\"");
        let mp_rev = idx("\"| w25-mempolicy-rev |\"");
        let corr_mp = idx("\"| corr-w25-mempolicy |\"");
        assert!(
            !(seal_rev < mp_impl && mp_impl < corr_seal),
            "F-W25MP-REV-3: `| w25-mempolicy |` still wedged \
             inside the seal trio"
        );
        assert!(
            corr_seal < mp_impl,
            "F-W25MP-REV-3: the mempolicy family must seat \
             after the seal trio"
        );
        assert_eq!(mp_rev, mp_impl + 1, "rev not pair-adjacent");
        assert_eq!(
            corr_mp,
            mp_rev + 1,
            "the corr row is not pair-adjacent to the review row"
        );
    }

    // === F-W25MP-REV-4: uart.h stale bound prose

    /// The header that defines MPOL_PREFERRED_MANY=5 and
    /// MPOL_MAX=6 now states the true refusal bound.
    #[test]
    fn corr_rev4_uart_bound6_healed() {
        let uart = read_anchor(UART_H);
        assert!(
            uart.contains("MPOL_PREFERRED_MANY=5"),
            "uart.h lost the MPOL_PREFERRED_MANY=5 constant"
        );
        assert!(
            uart.contains(">= MPOL_MAX=6 is -EINVAL"),
            "uart.h bound prose not healed to MPOL_MAX=6"
        );
    }

    // === F-W25MP-REV-5: mbd capture + flag name + numstat

    /// The mbd ok-expression now asserts the BIND policy
    /// readback for real: `pv` captures `w25mp_pol` between
    /// the F_ADDR and F_NODE calls and `pv ==
    /// W25MP_MPOL_BIND` is conjuncted into `ok` on the live
    /// family. Bit 8 is kernel-internal and unnamed on every
    /// lane surface. TRACK-U reads the measured +63/-0.
    #[test]
    fn corr_rev5_persona_and_tracker_healed() {
        let init = read_anchor(INIT_C);
        let mbd_at = init.find("mbd -- mbind").expect("mbd stage");
        let mbd_end = init[mbd_at..]
            .find("/* mem --")
            .map(|i| mbd_at + i)
            .unwrap_or(init.len());
        let window = &init[mbd_at..mbd_end];
        assert!(
            window.contains("long pv = w25mp_pol"),
            "mbd does not capture pv between the readbacks"
        );
        assert!(
            window.contains("pv == W25MP_MPOL_BIND"),
            "mbd ok-expression does not assert the BIND readback"
        );
        // The capture must precede the F_NODE overwrite.
        let pv_at = window.find("long pv = w25mp_pol").unwrap();
        let node_at = window.find("W25MP_F_NODE | W25MP_F_ADDR").unwrap();
        assert!(pv_at < node_at, "pv captured after the F_NODE call");
        // Bit 8 is described honestly on every lane surface.
        for path in [INIT_C, PROBE, LANE_DOC, UART_H] {
            assert!(
                !read_anchor(path).contains("MPOL_MF_LAZY"),
                "{path} still names bit 8 MPOL_MF_LAZY"
            );
        }
        let ledger = read_anchor(TRACKER);
        let row = tracker_row(&ledger, "w25-mempolicy");
        assert!(
            row.contains("+63/-0"),
            "TRACK-U impl row does not carry the measured +63/-0"
        );
        assert!(!row.contains("+65"), "TRACK-U impl row still claims +65");
    }

    // === The defect pins themselves: verbatim, unedited

    /// The five defect pins of the review pin file stand
    /// verbatim -- their names, the finding ids in the
    /// review doc, and the exact needle strings each pin
    /// probes (proving this lane edited the surfaces, never
    /// the assertions).
    #[test]
    fn corr_defect_pins_verbatim() {
        let rev = read_anchor(REV_PIN);
        for pin in [
            "defect_F_w25mp_rev1_guest_provenance",
            "defect_F_w25mp_rev2_stage_narrative",
            "defect_F_w25mp_rev3_rows_seat",
            "defect_F_w25mp_rev4_uart_stale_prose",
            "defect_F_w25mp_rev5_persona_and_tracker",
        ] {
            assert!(rev.contains(pin), "defect pin {pin} absent");
        }
        for fixed in [
            "!doc.contains(\"7.1.13\")",
            "!sidecar.contains(\"7.1.13\")",
            "!init.contains(\"buildroot\")",
            "!probe.contains(\"buildroot\")",
            "\"`gnz` maxnode=0\"",
            "\"`gpx` NULL-pol\"",
            "\"`gpu` policy read-back\"",
            "\"`spi` MPOL_INTERLEAVE\"",
            "\"`mb0` len-0 no-op\"",
            "\"`ml0` mbind(MPOL_LOCAL) reset\"",
            "\"MF_STRICT|MF_MOVE on own mm\"",
            "\"MPOL_PREFERRED_MANY (mode 5)\"",
            "\"bad flag bit (1<<3)\"",
            "\"`mmv` MOVE_ALL\"",
            "\"unmapped-range -EFAULT\"",
            "!uart.contains(\">= 5 is -EINVAL\")",
            "\"pv == 2\"",
            "\"w25mp_pol == 2\"",
            "\"pol == W25MP_MPOL_BIND\"",
            "\"pv ==\"",
            "!init.contains(\"MPOL_MF_LAZY\")",
            "!row.contains(\"+65\")",
        ] {
            assert!(rev.contains(fixed), "FIXED assert edited: {fixed}");
        }
        let doc = read_anchor(REVIEW_DOC);
        for id in [
            "F-W25MP-REV-1",
            "F-W25MP-REV-2",
            "F-W25MP-REV-3",
            "F-W25MP-REV-4",
            "F-W25MP-REV-5",
        ] {
            assert!(doc.contains(id), "finding {id} absent from the review doc");
        }
        let addendum = doc
            .split("## Corrective addendum (corr-w25-mempolicy)")
            .nth(1)
            .expect("corrective addendum missing");
        assert_eq!(
            addendum.matches("CLOSED").count(),
            5,
            "the addendum must close exactly the five findings"
        );
    }

    // === Scope guard: only the declared surfaces

    /// The lane delta over `origin/wave1/integration` is
    /// exactly the declared set: zero kernel/src/shared/
    /// libveridian/pm/vmm_smoke/init bytes; the `tools`
    /// delta is exactly the sanctioned init.c comment/mbd
    /// capture + uart.h bound prose; TRACKER touches only
    /// the w25-mempolicy rows (impl re-narration + the new
    /// corr END row); the review doc is append-only; the
    /// kernel/logs delta is the impl sidecar re-narration +
    /// the probe provenance + this lane's corr sidecar and
    /// evidence dir.
    #[test]
    fn corr_scope_declared_surfaces() {
        let base = merge_base();
        assert!(
            !base.is_empty(),
            "no merge-base with origin/wave1/integration"
        );
        assert_eq!(
            base, MERGE_BASE,
            "merge-base drifted off the lane's pinned base sha"
        );
        let window = format!("{BASE_SHA}..{LANE_HEAD}");
        let base = window.as_str();
        for scope in [
            "kernel/src",
            "shared",
            "libveridian",
            "pm",
            "vmm_smoke",
            "init",
        ] {
            let names = diff_names(base, &[scope]);
            assert!(
                names.is_empty(),
                "corr lane authored bytes in {scope}: {names:?}"
            );
        }
        // tools: exactly the two sanctioned files, and every
        // changed line is a comment line or one of the mbd
        // capture/assertion lines -- no syscall-site or
        // mark-emission bytes move.
        let mut tools = diff_names(base, &["tools"]);
        tools.sort();
        assert_eq!(
            tools,
            vec![INIT_C.to_string(), UART_H.to_string()],
            "tools delta must be exactly init.c + uart.h"
        );
        for line in diff_payload(&diff_text(base, UART_H), '-') {
            assert!(
                line.trim_start().starts_with('*'),
                "uart.h heal removed a non-comment line: {line}"
            );
        }
        let init_diff = diff_text(base, INIT_C);
        for line in diff_payload(&init_diff, '-') {
            let t = line.trim_start();
            assert!(
                t.starts_with('*')
                    || t.starts_with("/*")
                    || t == "long rb = w25mp_get(&w25mp_pol, w25mp_mask, 128,"
                    || t == "w25mp_mb_base, W25MP_F_ADDR);"
                    || t == "long nd = w25mp_get(&w25mp_pol, 0, 0, w25mp_mb_base,"
                    || t == "W25MP_F_NODE | W25MP_F_ADDR);"
                    || t == "long nv = w25mp_pol;"
                    || t.contains("ok =")
                    || t.contains("w25mp_eno")
                    || t.contains("rb == 0"),
                "init.c heal removed unexpected code: {line}"
            );
        }
        // TRACKER touched only the two mempolicy rows
        // (added blank separator lines are neutral).
        let tr_diff = diff_text(base, TRACKER);
        for sign in ['+', '-'] {
            for line in diff_payload(&tr_diff, sign) {
                assert!(
                    line.trim().is_empty()
                        || line.starts_with("| w25-mempolicy |")
                        || line.starts_with("| corr-w25-mempolicy"),
                    "TRACKER delta outside the mempolicy rows: {line}"
                );
            }
        }
        // lib.rs touched only the mempolicy ROWS re-seat /
        // admits and the END decl block.
        for line in diff_payload(&diff_text(base, LIB_RS), '-') {
            let t = line.trim();
            assert!(
                t.contains("w25-mempolicy") || t.contains("w25-memfd-seal"),
                "lib.rs removed a line outside the mempolicy seat: {line}"
            );
        }
        // The review doc is append-only.
        let rv_diff = diff_text(base, REVIEW_DOC);
        assert!(
            diff_payload(&rv_diff, '-').is_empty(),
            "review doc is not append-only"
        );
        // And the frozen pin files were never edited.
        assert!(
            diff_names(base, &["kernel/tests/r01a-host/src"])
                .iter()
                .all(|f| f == SELF_RS || f == LIB_RS),
            "corr lane edited a pin file other than its own"
        );
        // The full delta is the declared record surface +
        // this pin + the lane's own evidence dir, nothing
        // else.
        let declared = [
            GITIGNORE,
            TRACKER,
            CORR_DOC,
            REVIEW_DOC,
            SIDECAR,
            LIB_RS,
            SELF_RS,
            LANE_DOC,
            LANE_SIDECAR,
            INIT_C,
            UART_H,
            PROBE,
        ];
        for f in diff_names(base, &[]) {
            assert!(
                declared.contains(&f.as_str()) || f.starts_with("kernel/logs/corr-w25-mempolicy/"),
                "undeclared file in the lane delta: {f}"
            );
        }
    }

    // === Lane bookkeeping

    /// The corr lane's own bookkeeping: TRACK-U END row,
    /// lib.rs sorted MODS + sorted ROWS + END decl, corr doc,
    /// sidecar, review addendum marker, US-ASCII authored
    /// files + authored lines, and the `.gitignore`
    /// negations for the lane's gate/suite logs.
    #[test]
    fn corr_bookkeeping() {
        let ledger = read_anchor(TRACKER);
        let last_row = ledger
            .lines()
            .rfind(|l| l.starts_with("| "))
            .expect("a ledger row");
        assert!(
            last_row.starts_with("| corr-w25-mempolicy |") || successor_admits(last_row),
            "the END row admits this lane"
        );
        assert!(ledger.contains("| corr-w25-mempolicy |"));
        assert!(
            tracker_row(&ledger, "corr-w25-mempolicy").is_ascii(),
            "the corr ledger row is non-ASCII"
        );
        let lib = read_anchor(LIB_RS);
        let last_mod = lib
            .lines()
            .rfind(|l| l.trim_start().starts_with("pub mod "))
            .expect("a pub mod decl")
            .trim();
        assert!(
            last_mod == "pub mod r_corr_w25_mempolicy;" || successor_admits(last_mod),
            "the END decl block carries this pin"
        );
        assert!(
            lib.contains("pub mod r_corr_w25_mempolicy;"),
            "corr decl absent"
        );
        assert!(lib.contains("\"r_corr_w25_mempolicy\""), "MODS admit");
        assert!(lib.contains("\"| corr-w25-mempolicy |\""), "ROWS admit");
        assert!(anchor_path(CORR_DOC).exists(), "corr doc absent");
        assert!(anchor_path(SIDECAR).exists(), "sidecar absent");
        let corr = read_anchor(CORR_DOC);
        for id in [
            "F-W25MP-REV-1",
            "F-W25MP-REV-2",
            "F-W25MP-REV-3",
            "F-W25MP-REV-4",
            "F-W25MP-REV-5",
        ] {
            assert!(corr.contains(id), "corr doc missing {id}");
        }
        // US-ASCII: every wholly-authored file is ASCII, and
        // every authored *line* the lane adds to a shared
        // file is ASCII.
        for path in [
            SELF_RS,
            CORR_DOC,
            SIDECAR,
            INIT_C,
            UART_H,
            PROBE,
            LANE_SIDECAR,
        ] {
            assert!(read_anchor(path).is_ascii(), "non-ASCII in {path}");
        }
        let window = format!("{BASE_SHA}..{LANE_HEAD}");
        for path in [TRACKER, LIB_RS, GITIGNORE, REVIEW_DOC, LANE_DOC] {
            for line in diff_payload(&diff_text(&window, path), '+') {
                assert!(line.is_ascii(), "non-ASCII authored line in {path}");
            }
        }
        let rev = read_anchor(REVIEW_DOC);
        assert!(rev.contains(MARK), "review addendum unmarked");
        // The paired suite + gate logs land under
        // kernel/logs/corr-w25-mempolicy/ -- the .gitignore
        // negations keep them committable.
        let gi = read_anchor(GITIGNORE);
        for needle in [
            "!kernel/logs/corr-w25-mempolicy/**/*.log",
            "!kernel/logs/corr-w25-mempolicy/**/*.txt",
        ] {
            assert!(gi.contains(needle), ".gitignore missing {needle}");
        }
        let _ = repo_root();
    }
}
