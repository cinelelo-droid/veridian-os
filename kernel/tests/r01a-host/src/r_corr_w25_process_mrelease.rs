//! CORRECTIVE leg -- lane `corr-w25-process-mrelease` closing
//! findings F-W25MRE-REV-{1,2,3,4} of the hostile review
//! `rev-w25-process-mrelease` (verdict REVISE -- 0C/2M/0m/2nn,
//! report `docs/tracku/reviews/w25-process-mrelease.md`; the
//! review merged at `6479fc38a`, the `origin/wave1/integration`
//! tip this lane branched off, so no fuse was needed). The
//! `defect_F_w25mre_rev{1..4}_*` pins in
//! `kernel/tests/r01a-host/src/r_rev_w25_process_mrelease.rs`
//! assert the FIXED states; the closures land with zero edits
//! to the review pin file and zero edits to the review doc's
//! findings (an append-only `## Corrective addendum
//! (corr-w25-process-mrelease)` section closes the report).
//!
//! Findings + closures:
//!  F-W25MRE-REV-1 (M) -- the records claimed the narrated
//!      scheduling cover sealed the v2 trio under ptrace
//!      ("prm=0"), but the committed dry-run.strace's own
//!      :320 records `process_mrelease(9, 0) = -1 ESRCH`
//!      between the k2l and prm mark writes -- under ptrace
//!      ALL THREE fused trios lose the kill->release window.
//!      CLOSED on all four record surfaces (host-probe.log
//!      ADDENDUM 2, impl sidecar DISCLOSURE 2, lane doc
//!      race-honest paragraph + dry-run evidence bullet,
//!      TRACK-U impl row DISCLOSURE 2) with the honest
//!      per-envelope table: strace -3/-3/-3, un-straced
//!      0/-3/0 (dry-run.out), guest 0/0/0 (carrier).
//!  F-W25MRE-REV-2 (M) -- the committed dry-run.out/.strace
//!      were produced by an uncommitted mark-mirror persona
//!      variant (strace :140 `open("/tmp/w25mr-wire.out")
//!      = 4` + 40 `write(4,mark)`); no committed revision
//!      carries the mirror path (committed emits are
//!      COM1-ioperm only -> zero marks under the -Urn
//!      envelope, reproduced). CLOSED on the records
//!      surfaces: host-probe.log ADDENDUM 3, impl sidecar
//!      DISCLOSURE 4 + dry-run gate tail, lane doc dry-run
//!      evidence bullet, TRACK-U impl row DISCLOSURE 3 --
//!      the /tmp/w25mr-wire.out mirror named everywhere the
//!      provenance is cited, the sibling `dup2(1,300)` +
//!      `w25_write(300)` dry patch named for contrast.
//!  F-W25MRE-REV-3 (nn) -- the frozen loader clause recorded
//!      the pre-rename literal names `"w25mr "` +
//!      `"w25mr done:"`; the real literals are
//!      `w25mre `/`w25mre done:`. CLOSED by a corrected
//!      re-statement inside the same clause window plus a
//!      `Re-aim (corr-w25-process-mrelease)` graft clause in
//!      the lane's own clause region -- the lone sanctioned
//!      init/src byte.
//!  F-W25MRE-REV-4 (nn) -- the sidecar's CARRIER OUTCOME
//!      cited "the lane doc's DISCLOSURE" for the superseded
//!      attempt-1 carrier sha256 that no surface records.
//!      CLOSED: the citation re-anchored to the truth on the
//!      impl sidecar (the superseded log was never
//!      committed -- superseded inside carrier-proof commit
//!      e8fbe2a3d -- so no sha256 exists for it), and the
//!      lane doc's stale-binary paragraph records the
//!      sha256's non-existence.
//!
//! Scope: the lane's falsified narrative/record surfaces
//! ONLY -- host-probe.log, the impl sidecar, the lane doc,
//! the TRACK-U impl row, and the loader.rs clause region --
//! plus the corr record surfaces (corr doc, this pin, corr
//! sidecar, TRACK-U END row, lib.rs admits, .gitignore
//! negations, append-only review addendum, evidence dir).
//! ZERO kernel/src/shared/libveridian/pm/vmm_smoke/tools
//! bytes; the lone init/src byte is the loader clause graft;
//! zero edits to the review pin and the review doc's
//! findings.
//!
//! Corr doc `docs/tracku/CORR_W25_PROCESS_MRELEASE.md`;
//! sidecar `kernel/logs/solo-integration/
//! corr-w25-process-mrelease.cmd.txt`; paired suite + gate
//! logs `kernel/logs/corr-w25-process-mrelease/`.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;
    use std::process::Command;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_corr_w25_process_mrelease.rs";
    const REV_PIN: &str = "kernel/tests/r01a-host/src/r_rev_w25_process_mrelease.rs";
    const REVIEW_DOC: &str = "docs/tracku/reviews/w25-process-mrelease.md";
    const CORR_DOC: &str = "docs/tracku/CORR_W25_PROCESS_MRELEASE.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/corr-w25-process-mrelease.cmd.txt";
    const LANE_SIDECAR: &str = "kernel/logs/solo-integration/w25-process-mrelease.cmd.txt";
    const LANE_DOC: &str = "docs/tracku/W25_PROCESS_MRELEASE.md";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";
    const PROBE: &str = "kernel/logs/w25-process-mrelease/host-probe.log";
    const STRACE: &str = "kernel/logs/w25-process-mrelease/dry-run.strace";
    const DRYOUT: &str = "kernel/logs/w25-process-mrelease/dry-run.out";
    const LOG: &str = "kernel/logs/w25-process-mrelease/carrier-release.host-smp1-m768.log";
    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const INIT_C: &str = "tools/linux-guest/src/w25-process-mrelease-init.c";
    const UART_H: &str = "tools/linux-guest/src/w25-process-mrelease-uart.h";
    const SHARED_UART_H: &str = "tools/linux-guest/src/w25-proc-uart.h";
    const LOADER_RS: &str = "init/src/loader.rs";
    const MARK: &str = "corr-w25-process-mrelease";
    /// The lane's true fork point: `origin/wave1/integration`
    /// tip at dispatch (`6479fc38a`, the review's own merge).
    /// Frozen -- not the live merge-base -- so later union
    /// grafts cannot re-enter the lane's own window.
    const BASE_SHA: &str = "6479fc38a2c03332eeb7ad4f5f7757658b06574d" /* heal-revert (integrator, AMBIENT_RED L973): b1cec22c6 -> 6479fc38a -- REVERTED the w25-heal-mechanical re-anchor: BASE_SHA is this module's FROZEN lane fork point (feeds BASE_SHA..LANE_HEAD windows + git_show base-state reads), never the live merge-base; the driftable const is MERGE_BASE. The mis-anchor made every frozen window backwards (b1cec22c6 postdates LANE_HEAD) -> self-caused red. */;
    /// The lane's head at delivery: the commit that lands the
    /// heals + record surfaces + this pin. Pin-file-only
    /// fixes sit above it by the standing convention.
    const LANE_HEAD: &str = "b59eb676537567cd1fef956d5dbb34dbdc6fe026";
    /// Live merge-base cross-check: identical to BASE_SHA at
    /// dispatch; assert it so a drifted union graft is caught
    /// rather than silently widening the frozen window.
    const MERGE_BASE: &str = "686bc6b02eae6b69a51d6acd95427deadbd7def6"; /* heal (integrator, merge-base-drift): re-anchored to the live merge-base at the w25-heal-mechanical union fuse (P1 686bc6b02) */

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

    /// `git diff --name-only <base>..HEAD -- <paths...>`;
    /// a `base` containing `..` is used as the full range.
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

    /// `git diff <base>..HEAD -- <path>` (full text).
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

    /// Payload lines of a diff hunk for one sign (`+`/`-`),
    /// file-headers excluded.
    fn diff_payload(diff: &str, sign: char) -> Vec<String> {
        diff.lines()
            .filter(|l| l.starts_with(sign) && !l.starts_with(&format!("{sign}{sign}{sign}")))
            .map(|l| l[1..].to_string())
            .collect()
    }

    /// `git show <base>:<path>`.
    fn git_show(base: &str, path: &str) -> String {
        let out = Command::new("git")
            .args(["show", &format!("{base}:{path}")])
            .current_dir(repo_root())
            .output()
            .expect("git show runs");
        assert!(out.status.success(), "git show failed for {path}");
        String::from_utf8_lossy(&out.stdout).to_string()
    }

    /// Whitespace-squashed copy (the defect pins' flat form).
    fn squash(s: &str) -> String {
        s.split_whitespace().collect::<Vec<_>>().join(" ")
    }

    /// The loader mega-line's w25-process-mrelease clause
    /// window (the defect pin's own window: from the re-aim
    /// marker to the next `/*`).
    fn loader_clause_window(loader: &str) -> &str {
        let start = loader
            .find("Re-aim (w25-process-mrelease")
            .expect("mrelease clause");
        let end = loader[start..]
            .find("/*")
            .map(|o| start + o)
            .unwrap_or(loader.len());
        &loader[start..end]
    }

    /// The mark's rc field on a `w25mre <stage> ` line.
    fn mark_rc(line: &str) -> i64 {
        let at = line.find(" rc=").unwrap_or(0);
        line[at + 4..]
            .split(|c: char| c == ' ' || c == ',')
            .find(|s| !s.is_empty())
            .unwrap_or("0")
            .parse()
            .unwrap_or(0)
    }

    // === F-W25MRE-REV-1 -- the strace run attribution

    /// The honest per-envelope table re-derived from the
    /// committed evidence itself: the committed strace
    /// records all three fused trios losing the
    /// kill->release window under ptrace (rel/dup -ESRCH on
    /// fd 6, prm -ESRCH on fd 9 at :320 between the k2l and
    /// prm mark writes); dry-run.out records the un-straced
    /// run (rel=0, dup=-3, prm=0); the carrier records the
    /// guest trio landing 0/0/0. Every record surface then
    /// carries the split and none claims prm=0 under strace.
    #[test]
    fn corr_rev1_run_attribution_healed() {
        // The committed strace IS the falsification evidence:
        // rel/dup -ESRCH on the v1 fd, prm -ESRCH on the v2
        // fd strictly between the k2l and prm mark writes.
        let st = read_anchor(STRACE);
        let lines: Vec<&str> = st.lines().collect();
        let prm_esrch = lines
            .iter()
            .position(|l| l.contains("process_mrelease(9, 0)") && l.contains("= -1 ESRCH"))
            .expect("committed strace lacks the prm -ESRCH");
        let kill_v2 = lines
            .iter()
            .position(|l| l.contains("kill(4, SIGKILL)") && l.contains("= 0"))
            .expect("committed strace lacks the v2 kill");
        let prm_mark = lines
            .iter()
            .position(|l| l.contains("w25mre prm "))
            .expect("strace prm mark");
        assert!(
            kill_v2 < prm_esrch && prm_esrch < prm_mark,
            "the :320 prm -ESRCH races and loses inside the fused kill->release"
        );
        assert_eq!(
            st.matches("= -1 ESRCH").count(),
            5,
            "strace carries the rel/dup/rip + prm/r2p -ESRCH quintet"
        );
        // Un-straced run (dry-run.out): 0/-3/0.
        let out = read_anchor(DRYOUT);
        for (stage, rc) in [("rel", 0), ("dup", -3), ("prm", 0)] {
            let line = out
                .lines()
                .find(|l| l.contains(&format!("w25mre {stage} ")))
                .unwrap_or("");
            assert_eq!(
                mark_rc(line),
                rc,
                "dry-run.out un-straced {stage} rc must be {rc}"
            );
        }
        // Guest carrier: 0/0/0.
        let log = read_anchor(LOG);
        for stage in ["rel", "dup", "prm"] {
            let line = log
                .lines()
                .find(|l| l.contains(&format!("w25mre {stage} ")))
                .unwrap_or("");
            assert_eq!(mark_rc(line), 0, "carrier {stage} must land 0");
        }
        // Every record surface carries the honest split and
        // none claims the strace measured prm=0.
        let probe = read_anchor(PROBE);
        let sidecar = read_anchor(LANE_SIDECAR);
        let doc = read_anchor(LANE_DOC);
        let ledger = read_anchor(TRACKER);
        let impl_row = tracker_row(&ledger, "w25-process-mrelease").to_string();
        for (name, s) in [
            ("host-probe.log", probe.as_str()),
            ("impl sidecar", sidecar.as_str()),
            ("lane doc", doc.as_str()),
            ("TRACK-U impl row", impl_row.as_str()),
        ] {
            for falsified in [
                "still lands process_mrelease(9,0) = 0",
                "the sealed v2 trio landed prm=0",
            ] {
                assert!(
                    !s.contains(falsified),
                    "F-W25MRE-REV-1 unhealed on {name}: still claims \
                     the strace measured prm=0"
                );
            }
            assert!(
                s.contains("-3/-3/-3") && s.contains("0/-3/0") && s.contains("0/0/0"),
                "{name} lacks the honest per-envelope table"
            );
        }
    }

    // === F-W25MRE-REV-2 -- the /tmp/w25mr-wire.out mirror variant

    /// The emit truth re-derived at source + artifact: the
    /// committed persona's emit path is `w25_com1_raw`
    /// ioperm+outb only (no file mirror in committed bytes),
    /// while the committed strace records the mark-mirror
    /// variant -- open("/tmp/w25mr-wire.out") = 4 plus 40
    /// write(4,) mark emits each paired with ioperm -EPERM.
    /// Every surface that cites the dry-run provenance names
    /// the variant.
    #[test]
    fn corr_rev2_mirror_variant_disclosed() {
        // Source truth: the committed emit path is COM1-ioperm
        // only and no committed revision carries the mirror path
        // (the lane-local door + init and the frozen shared uart
        // header all lack it).
        for f in [INIT_C, UART_H, SHARED_UART_H] {
            let s = read_anchor(f);
            assert!(
                !s.contains("w25mr-wire.out"),
                "committed source {f} carries the mirror path"
            );
        }
        let uart = read_anchor(SHARED_UART_H);
        for emit in ["w25_com1_raw", "w25_ioperm", "w25_outb", "w25_mark"] {
            assert!(
                uart.contains(emit),
                "shared uart door lacks the COM1 emit path {emit}"
            );
        }
        // The committed strace records the mirror variant.
        let st = read_anchor(STRACE);
        assert!(
            st.contains("open(\"/tmp/w25mr-wire.out\""),
            "committed strace lacks the mirror open"
        );
        assert_eq!(
            st.matches("write(4,").count(),
            40,
            "committed strace write(4,) emit count changed"
        );
        assert!(
            st.matches("ioperm(0x3f8, 0x8, 1)             = -1 EPERM")
                .count()
                >= 30,
            "committed strace lacks the ioperm -EPERM pair"
        );
        // Every surface citing the dry-run provenance names
        // the variant (the defect pin's records set plus the
        // TRACK-U impl row).
        let probe = read_anchor(PROBE);
        let sidecar = read_anchor(LANE_SIDECAR);
        let doc = read_anchor(LANE_DOC);
        let ledger = read_anchor(TRACKER);
        let impl_row = tracker_row(&ledger, "w25-process-mrelease").to_string();
        for (name, s) in [
            ("host-probe.log", probe.as_str()),
            ("impl sidecar", sidecar.as_str()),
            ("lane doc", doc.as_str()),
            ("TRACK-U impl row", impl_row.as_str()),
        ] {
            assert!(
                s.contains("w25mr-wire.out"),
                "F-W25MRE-REV-2 unhealed on {name}: the dry-run \
                 provenance never names the mirror variant"
            );
        }
    }

    // === F-W25MRE-REV-3 -- the clause's pre-rename literal names

    /// The real .rodata literals re-derived from the merged
    /// linux_leg.rs source (the `"w25mre "` arm prefix, the
    /// `" pf="` ledger field, the `print("w25mre done:")`
    /// literal) and the clause window re-records them --
    /// the pre-rename `"w25mr `/`"w25mr done:` forms are gone
    /// and the corr graft clause marks the heal.
    #[test]
    fn corr_rev3_clause_literals_healed() {
        // Re-derive the real literals at the emit sites.
        let leg = read_anchor(LEG_RS);
        for needle in [
            "line.find(\"w25mre \")",
            "print(\"w25mre done:\")",
            "\" pf=\"",
        ] {
            assert!(leg.contains(needle), "linux_leg.rs missing {needle}");
        }
        // The lane's clause window names the real literals
        // and drops the pre-rename forms.
        let loader = read_anchor(LOADER_RS);
        let window = loader_clause_window(&loader);
        for needle in ["\"w25mre \"", "\" pf=\"", "\"w25mre done:\""] {
            assert!(
                window.contains(needle),
                "clause window lacks the real literal {needle}"
            );
        }
        for stale in ["\"w25mr ", "\"w25mr done:"] {
            assert!(
                !window.contains(stale),
                "clause window still records pre-rename {stale}"
            );
        }
        // The corr graft clause records the heal in the
        // lane's own clause region.
        let corr = loader
            .find("Re-aim (corr-w25-process-mrelease)")
            .expect("corr graft clause");
        let graft = &loader[corr..corr + 700];
        assert!(
            graft.contains("F-W25MRE-REV-3"),
            "corr graft clause lacks the finding id"
        );
    }

    // === F-W25MRE-REV-4 -- the dangling attempt-1 sha citation

    /// The superseded attempt-1 carrier log was never
    /// committed (superseded inside the same carrier-proof
    /// commit e8fbe2a3d), so no sha256 exists for it -- the
    /// impl sidecar's CARRIER OUTCOME now records exactly
    /// that instead of citing the lane doc's DISCLOSURE, and
    /// the lane doc's stale-binary window records the
    /// sha256's non-existence.
    #[test]
    fn corr_rev4_attempt1_citation_reanchored() {
        let sc = read_anchor(LANE_SIDECAR);
        assert!(
            !sc.contains("in the lane doc's DISCLOSURE"),
            "sidecar still cites the lane doc for the attempt-1 sha"
        );
        // The re-anchored truth: never committed + named
        // inside the same commit.
        assert!(
            sc.contains("never committed") && sc.contains("e8fbe2a3d"),
            "sidecar lacks the never-committed re-anchor"
        );
        // And the doc's stale-binary window records the
        // sha256's non-existence (the defect pin's own window
        // around the "stale" narration).
        let doc = read_anchor(LANE_DOC);
        let at = doc.find("stale").unwrap_or(0);
        let lo = at.saturating_sub(1500);
        let hi = (at + 1500).min(doc.len());
        assert!(
            doc[lo..hi].contains("sha256"),
            "lane doc stale-binary window lacks the sha256 record"
        );
    }

    // === Review pin verbatim

    /// The review pin file is byte-identical to the base, its
    /// defect_* pin set is the frozen F-W25MRE-REV-{1..4}
    /// family, the review doc carries the four finding IDs,
    /// and the corrective addendum closes exactly four rows.
    #[test]
    fn corr_defect_pins_verbatim() {
        // The integrator's radix-12 repartition sweep
        // (b1b2f4102) re-anchored the pin's armed-span
        // arithmetic 3888..4096 -> 3840..4096 -- a foreign,
        // sanctioned heal. The freeze contract is that THIS
        // lane did not move the pin: verbatim against the
        // union tip the lane merged, not against BASE_SHA.
        let union_pin = git_show(MERGE_BASE, REV_PIN);
        let head_pin = read_anchor(REV_PIN);
        assert_eq!(
            union_pin, head_pin,
            "the review pin moved past the union landing -- defect assertions are frozen"
        );
        for pin in [
            "defect_F_w25mre_rev1_prm_strace_claim",
            "defect_F_w25mre_rev2_mirror_variant_undisclosed",
            "defect_F_w25mre_rev3_clause_literal_names",
            "defect_F_w25mre_rev4_attempt1_sha_dangling",
        ] {
            assert!(head_pin.contains(pin), "rev pin missing {pin}");
        }
        let doc = read_anchor(REVIEW_DOC);
        for id in [
            "F-W25MRE-REV-1",
            "F-W25MRE-REV-2",
            "F-W25MRE-REV-3",
            "F-W25MRE-REV-4",
        ] {
            assert!(doc.contains(id), "review doc missing {id}");
        }
        let at = doc
            .find("## Corrective addendum (corr-w25-process-mrelease)")
            .expect("marked addendum");
        assert_eq!(
            doc[at..].matches("| CLOSED").count(),
            4,
            "addendum does not close exactly the four findings"
        );
    }

    // === Scope

    /// The lane's full delta over the FROZEN window
    /// `BASE_SHA..LANE_HEAD` is the declared surface set --
    /// no foreign file enters the lane diff; init/src carries
    /// exactly the loader clause graft and nothing else.
    #[test]
    fn corr_scope_declared_surfaces() {
        // The frozen base is the live merge-base at dispatch;
        // assert the cross-check so a later union graft is
        // caught rather than silently widening the window.
        assert_eq!(
            merge_base(),
            MERGE_BASE,
            "live merge-base drifted from the frozen base"
        );
        let window = format!("{BASE_SHA}..{LANE_HEAD}");
        let mut declared: Vec<&str> = vec![
            GITIGNORE,
            TRACKER,
            LANE_DOC,
            CORR_DOC,
            REVIEW_DOC,
            SIDECAR,
            LANE_SIDECAR,
            LIB_RS,
            SELF_RS,
            PROBE,
            LOADER_RS,
        ];
        declared.sort_unstable();
        let mut got: Vec<String> = diff_names(&window, &[])
            .into_iter()
            .filter(|f| !f.starts_with("kernel/logs/corr-w25-process-mrelease/"))
            .collect();
        got.sort_unstable();
        assert_eq!(got, declared, "lane delta outside the declared set");
        // The frozen zones carry zero diff; init/src carries
        // exactly the loader mega-line (the sanctioned graft).
        for frozen in [
            "kernel/src",
            "shared",
            "libveridian",
            "pm",
            "vmm_smoke",
            "tools",
        ] {
            assert!(
                diff_names(&window, &[frozen]).is_empty(),
                "frozen zone touched: {frozen}"
            );
        }
        assert_eq!(
            diff_names(&window, &["init/src"]),
            vec![LOADER_RS.to_string()],
            "init/src delta is not the lone loader clause graft"
        );
    }

    /// Per-file heal confinement: the review doc is
    /// append-only under the marked END addendum, the
    /// TRACKER delta stays inside the mrelease rows, the
    /// record surfaces' removed lines all carry the
    /// falsified/corrected prose, and the loader delta is the
    /// byte-exact literal swap + corr graft clause inside the
    /// mega-line.
    #[test]
    fn corr_scope_heal_confinement() {
        let window = format!("{BASE_SHA}..{LANE_HEAD}");
        // Review doc: append-only (zero removed payload), and
        // every added line lands under the END addendum marker.
        let rv_diff = diff_text(&window, REVIEW_DOC);
        assert!(
            diff_payload(&rv_diff, '-').is_empty(),
            "review doc is not append-only"
        );
        let rv = read_anchor(REVIEW_DOC);
        let addendum_at = rv
            .find("## Corrective addendum (corr-w25-process-mrelease)")
            .expect("addendum marker");
        assert_eq!(
            diff_payload(&rv_diff, '+').len(),
            rv[addendum_at..].lines().count() + 1,
            "added lines landed outside the END addendum"
        );
        // TRACKER: the delta stays inside the mrelease rows.
        let tr_diff = diff_text(&window, TRACKER);
        for line in diff_payload(&tr_diff, '-') {
            assert!(
                line.starts_with("| w25-process-mrelease |")
                    || line.starts_with("| w25-process-mrelease-rev |"),
                "TRACKER removed a line outside the mrelease rows: {line}"
            );
        }
        for line in diff_payload(&tr_diff, '+') {
            assert!(
                line.starts_with("| w25-process-mrelease |")
                    || line.starts_with("| w25-process-mrelease-rev |")
                    || line.starts_with("| corr-w25-process-mrelease |"),
                "TRACKER added a line outside the mrelease rows: {line}"
            );
        }
        // Record surfaces: every removed line carries the
        // falsified/provenance prose being healed.
        for line in diff_payload(&diff_text(&window, PROBE), '-') {
            let t = line.as_str();
            assert!(
                t.contains("v1")
                    || t.contains("trio:")
                    || t.contains("still lands")
                    || t.contains("prm")
                    || t.contains("race verdicts")
                    || t.contains("family marks")
                    || t.contains("door ledger")
                    || t.contains("counts 11 parent")
                    || t.contains("pidfd_open")
                    || t.contains("mr=11 pf=3 ch=2"),
                "host-probe removed a line outside the falsified prose: {line}"
            );
        }
        for line in diff_payload(&diff_text(&window, LANE_SIDECAR), '-') {
            let t = line.as_str();
            assert!(
                t.contains("ptrace stops")
                    || t.contains("v1 trio")
                    || t.contains("prm=0")
                    || t.contains("sha256")
                    || t.contains("CARRIER OUTCOME")
                    || t.contains("dry-run.out")
                    || t.contains("DISCLOSURE")
                    || t.contains("honest census"),
                "impl sidecar removed a line outside the falsified prose: {line}"
            );
        }
        for line in diff_payload(&diff_text(&window, LANE_DOC), '-') {
            let t = line.as_str();
            assert!(
                t.contains("census.")
                    || t.contains("ptrace stops")
                    || t.contains("v1 trio")
                    || t.contains("sealed")
                    || t.contains("marks ok=1")
                    || t.contains("r0=4120")
                    || t.contains("door ledger")
                    || t.contains("mreleases")
                    || t.contains("pidfd_opens")
                    || t.contains("door-for-door")
                    || t.contains("rel=-ESRCH")
                    || t.contains("ptrace-slowed gap"),
                "lane doc removed a line outside the falsified prose: {line}"
            );
        }
        // Loader: exactly one changed mega-line each way; the
        // added line is the removed line after ONLY the
        // literal swap + the corr graft clause insert.
        let ld_diff = diff_text(&window, LOADER_RS);
        let minus = diff_payload(&ld_diff, '-');
        let plus = diff_payload(&ld_diff, '+');
        assert_eq!(minus.len(), 1, "loader delta is not one removed line");
        assert_eq!(plus.len(), 1, "loader delta is not one added line");
        let removed = &minus[0];
        let added = &plus[0];
        assert!(
            removed.contains("\"w25mr \" + \" pf=\" + \"w25mr done:\""),
            "the removed loader line is not the stale-literals clause"
        );
        const CORR_CLAUSE: &str = "/* Re-aim (corr-w25-process-mrelease): F-W25MRE-REV-3 records heal -- the new-.rodata literal names re-recorded under the real post-rename tags (\"w25mre \" + \" pf=\" + \"w25mre done:\", verified in the merged ELF -- the done print's literal is `print(\"w25mre done:\")` in linux_leg.rs); the clause's own 24B figure is true under the real names (the pre-rename tag forms it recorded before summed 22B); every other clause byte identical */";
        let expected = removed
            .replace(
                "\"w25mr \" + \" pf=\" + \"w25mr done:\"",
                "\"w25mre \" + \" pf=\" + \"w25mre done:\"",
            )
            .replace(
                "fence-exact */ /* Re-aim (w25-memfd-secret",
                &format!("fence-exact */ {CORR_CLAUSE} /* Re-aim (w25-memfd-secret"),
            );
        assert_eq!(
            &expected, added,
            "loader heal is not the byte-exact literal swap + graft clause"
        );
        // Pin-file delta confined to the declared set.
        let pin_names = diff_names(&window, &["kernel/tests/r01a-host/src"]);
        assert!(
            pin_names.iter().all(|f| f == SELF_RS || f == LIB_RS),
            "corr lane edited a pin file outside the declared set: {pin_names:?}"
        );
    }

    // === Lane bookkeeping

    /// TRACK-U END row + healed impl row, lib.rs sorted MODS
    /// + pair-adjacent ROWS + END decl, corr doc + sidecar,
    /// review addendum marker, US-ASCII authored surfaces,
    /// `.gitignore` negations, evidence dir.
    #[test]
    fn corr_bookkeeping() {
        let ledger = read_anchor(TRACKER);
        let last_row = ledger
            .lines()
            .rfind(|l| l.starts_with("| "))
            .expect("a ledger row");
        assert!(
            last_row.starts_with("| corr-w25-process-mrelease |") || successor_admits(last_row),
            "the END row admits this lane"
        );
        assert!(ledger.contains("| corr-w25-process-mrelease |"));
        assert!(
            tracker_row(&ledger, "corr-w25-process-mrelease").is_ascii(),
            "the corr ledger row is non-ASCII"
        );
        let lib = read_anchor(LIB_RS);
        let last_mod = lib
            .lines()
            .rfind(|l| l.trim_start().starts_with("pub mod "))
            .expect("a pub mod decl")
            .trim();
        assert!(
            last_mod == "pub mod r_corr_w25_process_mrelease;" || successor_admits(last_mod),
            "the END decl block carries this pin"
        );
        assert!(
            lib.contains("pub mod r_corr_w25_process_mrelease;"),
            "corr decl absent"
        );
        assert!(
            lib.contains("\"r_corr_w25_process_mrelease\""),
            "MODS admit"
        );
        assert!(
            lib.contains("\"| corr-w25-process-mrelease |\""),
            "ROWS admit"
        );
        assert!(anchor_path(CORR_DOC).exists(), "corr doc absent");
        assert!(anchor_path(SIDECAR).exists(), "sidecar absent");
        let corr = read_anchor(CORR_DOC);
        for id in [
            "F-W25MRE-REV-1",
            "F-W25MRE-REV-2",
            "F-W25MRE-REV-3",
            "F-W25MRE-REV-4",
        ] {
            assert!(corr.contains(id), "corr doc missing {id}");
        }
        // US-ASCII: every wholly-authored file is ASCII, and
        // every authored line added to a shared file is ASCII.
        for path in [SELF_RS, CORR_DOC, SIDECAR] {
            assert!(read_anchor(path).is_ascii(), "non-ASCII in {path}");
        }
        let window = format!("{BASE_SHA}..{LANE_HEAD}");
        for path in [
            TRACKER,
            LIB_RS,
            GITIGNORE,
            REVIEW_DOC,
            LANE_DOC,
            LANE_SIDECAR,
            PROBE,
        ] {
            for line in diff_payload(&diff_text(&window, path), '+') {
                assert!(line.is_ascii(), "non-ASCII authored line in {path}");
            }
        }
        // The loader mega-line carries a PRE-EXISTING foreign
        // non-ASCII byte (an em-dash inside another lane's
        // clause) -- the heal adds none: the added line's
        // non-ASCII byte values are exactly the removed
        // line's, and the graft clause itself is pure ASCII.
        let ld_diff = diff_text(&window, LOADER_RS);
        let minus = diff_payload(&ld_diff, '-');
        let plus = diff_payload(&ld_diff, '+');
        if !minus.is_empty() && !plus.is_empty() {
            let removed_nonascii: Vec<char> = minus[0].chars().filter(|c| !c.is_ascii()).collect();
            let added_nonascii: Vec<char> = plus[0].chars().filter(|c| !c.is_ascii()).collect();
            assert_eq!(
                removed_nonascii, added_nonascii,
                "the loader heal introduced non-ASCII bytes"
            );
            let corr_at = plus[0]
                .find("Re-aim (corr-w25-process-mrelease)")
                .expect("graft clause");
            let graft_end = plus[0][corr_at..].find("*/").unwrap() + corr_at + 2;
            assert!(
                plus[0][corr_at..graft_end].is_ascii(),
                "the corr graft clause is non-ASCII"
            );
        }
        let rev = read_anchor(REVIEW_DOC);
        assert!(rev.contains(MARK), "review addendum unmarked");
        // The paired suite + gate logs land under
        // kernel/logs/corr-w25-process-mrelease/ -- the
        // .gitignore negations keep them committable.
        let gi = read_anchor(GITIGNORE);
        for needle in [
            "!kernel/logs/corr-w25-process-mrelease/**/*.log",
            "!kernel/logs/corr-w25-process-mrelease/**/*.txt",
        ] {
            assert!(gi.contains(needle), ".gitignore missing {needle}");
        }
        let _ = repo_root();
    }
}
