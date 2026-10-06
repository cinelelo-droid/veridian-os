//! CORRECTIVE leg -- lane `corr-w25-mremap` closing the
//! three findings of the hostile review `rev-w25-mremap`
//! (verdict REVISE -- 0C/0M/2m/1nn, report
//! `docs/tracku/reviews/w25-mremap.md`; this lane
//! branched off `origin/wave1/integration` tip
//! `336d76130` -- the tip carrying this review's own
//! merge `05461c5d2`, with the corr-w25-scm-rights merge
//! on top; the review merge was already in, so no fuse
//! was needed). All three findings are committed-record
//! falsities on the impl sidecar
//! `kernel/logs/solo-integration/w25-mremap.cmd.txt` plus
//! the paired-suite record files
//! `kernel/logs/w25-mremap/{comm-head-only,comm-healed}.txt`;
//! the `defect_*_w25mr_rev*` pins in the frozen
//! `kernel/tests/r01a-host/src/r_rev_w25_mremap.rs` assert
//! the corrected states and this module re-derives the
//! healed states host-side: the true head-only/healed sets
//! are recomputed from the committed suite failed lists
//! (the comm -23 / comm -13 directions in-pin), the
//! host-kernel mremap probe is re-compiled and re-run on
//! this box (a same-size MAYMOVE returns the old VA on
//! real Linux; DONTUNMAP same-size relocates), and the
//! frozen carrier's `w25rtc done:` / `w25mf done:` lines
//! are re-parsed. Zero edits to the review pin file, the
//! impl pin, and every production surface (kernel/src,
//! shared, libveridian, vmm_smoke, init, pm, tools); the
//! review doc's findings stand verbatim (an append-only
//! `## Corrective addendum (corr-w25-mremap)` section
//! closes the report).
//!
//! Findings + closures:
//!  F-W25MR-REV-1 (m) -- the paired-suite attribution was
//!      inverted: comm-head-only.txt committed empty while
//!      comm-healed.txt carried the 12 TRUE head-only
//!      lines. CLOSED: comm-head-only.txt carries exactly
//!      the recomputed 12, comm-healed.txt is empty, and
//!      the sidecar records the honest direction +
//!      classification (4 stage_span armed-literal
//!      displacements + 8 review_bookkeeping dirty-tree
//!      scope trips; the serial base re-run is disclosed
//!      as circular evidence, not a flake proof).
//!  F-W25MR-REV-2 (m) -- the host-verification claim was
//!      impossible as written: a same-size
//!      mremap(.., MREMAP_MAYMOVE) on a real Linux host
//!      returns the old VA, so the persona's `mov` verdict
//!      (nva != map) fails and the persona parks before
//!      the later marks emit. CLOSED: the claim is scoped
//!      to the verdicts a real host reaches and names the
//!      veridian-specific same-size relocation choice the
//!      wire records.
//!  F-W25MR-REV-3 (nn) -- "the sibling lanes' censuses
//!      print all-zero on this run" was falsified by
//!      `w25rtc done:` (device-ambient counters idx=32
//!      drd=30 dwr=2 uip=6 bcd=19 sts=5) and `w25mf done:`
//!      (u64::MAX sentinel ledgers). CLOSED: the sweep
//!      scopes to mark-driven censuses and names both
//!      exceptions verbatim.
//!
//! Corr doc `docs/tracku/CORR_W25_MREMAP.md`; sidecar
//! `kernel/logs/solo-integration/corr-w25-mremap.cmd.txt`;
//! gate logs `kernel/logs/corr-w25-mremap/`.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;
    use std::collections::BTreeSet;
    use std::process::Command;
    use std::sync::OnceLock;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_corr_w25_mremap.rs";
    const REV_PIN: &str = "kernel/tests/r01a-host/src/r_rev_w25_mremap.rs";
    const IMPL_PIN: &str = "kernel/tests/r01a-host/src/r_w25_mremap.rs";
    const REVIEW_DOC: &str = "docs/tracku/reviews/w25-mremap.md";
    const CORR_DOC: &str = "docs/tracku/CORR_W25_MREMAP.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/corr-w25-mremap.cmd.txt";
    const LANE_SIDECAR: &str = "kernel/logs/solo-integration/w25-mremap.cmd.txt";
    const LANE_DOC: &str = "docs/tracku/W25_MREMAP.md";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";
    const LOG: &str = "kernel/logs/w25-mremap/carrier-release.host-smp1-m768.log";
    const LOG_CMD: &str = "kernel/logs/w25-mremap/carrier-release.host-smp1-m768.cmd.txt";
    const INIT_C: &str = "tools/linux-guest/src/w25-mremap-init.c";
    const LANE_HEAD_ONLY: &str = "kernel/logs/w25-mremap/comm-head-only.txt";
    const LANE_HEALED: &str = "kernel/logs/w25-mremap/comm-healed.txt";
    const LANE_BASE_FAILED: &str = "kernel/logs/w25-mremap/suite-base-01bb-failed.txt";
    const LANE_HEAD_FAILED: &str = "kernel/logs/w25-mremap/suite-head-failed.txt";
    const HOST_VERIFY: &str = "kernel/logs/rev-w25-mremap/host-verify.txt";
    const DIFF: &str = "kernel/logs/corr-w25-mremap/suite-failed-diff.txt";
    const BASE_FAILED: &str = "kernel/logs/corr-w25-mremap/base-failed.txt";
    const HEAD_FAILED: &str = "kernel/logs/corr-w25-mremap/head-failed.txt";
    const MARK: &str = "corr-w25-mremap";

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

    /// The lane-authored window. heal (integrator): the
    /// head-relative `git merge-base HEAD
    /// origin/wave1/integration` resolves to the lane head
    /// once the branch lands, collapsing the scope window
    /// onto the merge resolution's foreign union rows --
    /// re-anchored to the literal authored range
    /// `336d76130..2e363e80` (lane base .. merge second
    /// parent), stable under every later merge.
    fn merge_base() -> String {
        "336d76130..2e363e80".to_string()
    }

    /// `git diff --name-only <base> -- <paths...>`; `base`
    /// is the literal lane window from `merge_base()`.
    fn diff_names(base: &str, paths: &[&str]) -> Vec<String> {
        let range = base.to_string();
        let mut args = vec!["diff", "--name-only", range.as_str(), "--"];
        args.extend(paths);
        git(&args).lines().map(|s| s.to_string()).collect()
    }

    /// The committed unified diff of `path` over the lane
    /// window (changed lines only count for scope guards).
    fn diff_text(base: &str, path: &str) -> String {
        let range = base.to_string();
        git(&["diff", "-U0", range.as_str(), "--", path])
    }

    /// `path` holds only US-ASCII bytes.
    fn assert_ascii(path: &str) {
        let bytes = std::fs::read(repo_root().join(path)).unwrap_or_else(|e| panic!("{path}: {e}"));
        let bad = bytes.iter().filter(|b| !b.is_ascii()).count();
        assert_eq!(bad, 0, "{path} carries {bad} non-ASCII bytes");
    }

    /// The host-kernel mremap probe re-compiled and re-run
    /// on this box, mirroring the review's host-verify.txt
    /// measurement: (a) a same-size mremap(..,
    /// MREMAP_MAYMOVE) -- real Linux returns the old VA
    /// (relocation is only attempted for a blocked grow),
    /// so the persona's `mov` verdict (nva != map) fails
    /// and parks it; (b) a same-size mremap(..,
    /// MAYMOVE|DONTUNMAP) -- the only flag forcing a
    /// same-size move: contents preserved at the new VA
    /// and the old VMA re-faults zeros (the guest's dtm
    /// verdict).
    fn host_probe() -> &'static String {
        static OUT: OnceLock<String> = OnceLock::new();
        OUT.get_or_init(|| {
            let dir = repo_root().join("target/corr-w25-mremap-host");
            std::fs::create_dir_all(&dir).expect("host out dir");
            let src = dir.join("probe.c");
            let bin = dir.join("probe");
            std::fs::write(
                &src,
                r#"
#define _GNU_SOURCE
#include <sys/mman.h>
#include <stdio.h>
#include <string.h>
#include <unistd.h>
int main(void){
    void *m=mmap(0, 8192, PROT_READ|PROT_WRITE, MAP_PRIVATE|MAP_ANONYMOUS,-1,0);
    if(m==MAP_FAILED) return 2;
    memset(m,0xA5,8192);
    void *v=mremap(m, 8192, 8192, MREMAP_MAYMOVE);
    if(v==MAP_FAILED) return 3;
    void *d=mmap(0, 8192, PROT_READ|PROT_WRITE, MAP_PRIVATE|MAP_ANONYMOUS,-1,0);
    if(d==MAP_FAILED) return 4;
    memset(d,0x5A,8192);
    void *n2=mremap(d, 8192, 8192, MREMAP_MAYMOVE|MREMAP_DONTUNMAP);
    int pv = n2!=MAP_FAILED && n2!=d && ((volatile char*)n2)[0]==(char)0x5A;
    int zr = ((volatile char*)d)[0]==0;
    printf("same_size_maymove_moved=%d dtm_moved=%d dtm_pv=%d dtm_zr=%d\n",
           v!=m, n2!=MAP_FAILED && n2!=d, pv, zr);
    return 0;
}
"#,
            )
            .expect("probe.c write");
            let build = Command::new("gcc")
                .args(["-O2", "-o"])
                .arg(&bin)
                .arg(&src)
                .current_dir(repo_root())
                .output()
                .expect("gcc runs");
            assert!(
                build.status.success(),
                "probe build failed: {}",
                String::from_utf8_lossy(&build.stderr)
            );
            let run = Command::new(&bin)
                .current_dir(repo_root())
                .output()
                .expect("probe runs");
            assert!(run.status.success(), "probe exited nonzero");
            String::from_utf8(run.stdout).expect("probe stdout utf8")
        })
    }

    // === F-W25MR-REV-1 (m): the comm direction is honest.

    /// The true head-only + healed sets are recomputed off
    /// the committed suite failed lists (the comm -23 /
    /// comm -13 directions in-pin): 12 head-only lines --
    /// 4 stage_span-family pins displaced by the lane's
    /// own armed re-aim (`limit: 4066` asserts green at
    /// base, red at head) + 8 review_bookkeeping pins
    /// tripping on the suite's dirty pre-commit working
    /// tree -- and zero healed lines. comm-head-only.txt
    /// now carries exactly the recomputed set,
    /// comm-healed.txt is empty, and the sidecar narrates
    /// the honest direction + classes (the serial base
    /// re-run disclosed as circular evidence).
    #[test]
    fn corr_rev1_comm_direction_honest() {
        // Re-derive the true sets from the committed lists.
        let head = read_anchor(LANE_HEAD_FAILED);
        let base = read_anchor(LANE_BASE_FAILED);
        let hset: BTreeSet<&str> = head.lines().collect();
        let bset: BTreeSet<&str> = base.lines().collect();
        let head_only: Vec<&str> = hset.difference(&bset).copied().collect();
        let healed: Vec<&str> = bset.difference(&hset).copied().collect();
        assert_eq!(head_only.len(), 12, "true head-only drifted");
        assert!(healed.is_empty(), "true healed set non-empty");
        // The two sanctioned classes, counted in-pin.
        assert_eq!(
            head_only
                .iter()
                .filter(|l| l.contains("stage_span"))
                .count(),
            4,
            "armed-literal displacement class drifted"
        );
        assert_eq!(
            head_only
                .iter()
                .filter(|l| l.contains("review_bookkeeping"))
                .count(),
            8,
            "dirty-tree scope-trip class drifted"
        );
        for needle in [
            "r_w25_itimer::tests::stage_span_reaimed",
            "r_rev_w25_userfaultfd::tests::stage_span_chain_verbatim",
            "r_rev_w25_userfaultfd::tests::defect_C_w25uf_rev1_stage_span_under_armed",
            "r_corr_w25_userfaultfd::tests::corr_rev1_stage_span_healed",
        ] {
            assert!(
                head_only.iter().any(|l| l.contains(needle)),
                "head-only set lost {needle}"
            );
        }
        // The committed comm files now hold the honest
        // direction -- exactly the recomputed sets.
        let ho = read_anchor(LANE_HEAD_ONLY);
        let recorded: BTreeSet<&str> = ho.lines().collect();
        let want: BTreeSet<&str> = head_only.iter().copied().collect();
        assert_eq!(
            recorded, want,
            "comm-head-only.txt != the true head-only set"
        );
        let he = read_anchor(LANE_HEALED);
        assert!(he.trim().is_empty(), "comm-healed.txt non-empty");
        // The sidecar narrates the honest direction and both
        // classes; the inverted record's literals are gone.
        let sidecar = read_anchor(LANE_SIDECAR);
        for bad in ["ZERO head-only", "no newly-red test at all", "proven flake"] {
            assert!(!sidecar.contains(bad), "inverted record survives: {bad}");
        }
        for needle in [
            "head-only",
            "comm-head-only.txt",
            "comm-healed.txt is empty",
            "stage_span",
            "review_bookkeeping",
            "dirty",
            "circular",
            "armed-literal",
        ] {
            assert!(
                sidecar.contains(needle),
                "sidecar missing honest record: {needle}"
            );
        }
    }

    // === F-W25MR-REV-2 (m): the host-probe claim is scoped
    //        to what a real kernel produces.

    /// The persona's `mov` verdict requires `nva != map`
    /// (relocation). On a real Linux host a same-size
    /// mremap(.., MREMAP_MAYMOVE) returns the old VA -- so
    /// `mov` fails and `fail("mov")` parks the persona
    /// before the later marks emit; the full mark chain is
    /// unproducible there. The review's recorded probe is
    /// re-compiled and re-run on this box: same-size
    /// MAYMOVE does NOT move; DONTUNMAP same-size DOES
    /// relocate with contents preserved and the old VMA
    /// re-faulting zeros (the guest's dtm verdict). The
    /// sidecar's claim is now scoped to the verdicts a
    /// real host reaches.
    #[test]
    fn corr_rev2_host_verify_scoped() {
        // Premise: the persona still requires relocation for
        // mov, and the review's recorded probe still
        // carries the same-VA measure.
        let init = read_anchor(INIT_C);
        assert!(init.contains("nva != map"), "mov verdict drifted");
        let host = read_anchor(HOST_VERIFY);
        for needle in ["same-size", "MAYMOVE", "same VA", "6.8"] {
            assert!(host.contains(needle), "host evidence missing {needle}");
        }
        // Re-compiled + re-run on this box's kernel.
        let probe = host_probe();
        assert!(
            probe.contains("same_size_maymove_moved=0"),
            "host same-size MAYMOVE relocated: {probe}"
        );
        assert!(
            probe.contains("dtm_moved=1")
                && probe.contains("dtm_pv=1")
                && probe.contains("dtm_zr=1"),
            "host DONTUNMAP same-size did not relocate + zero-refault: {probe}"
        );
        // The sidecar records the scoped claim and names
        // the veridian-specific choice.
        let sidecar = read_anchor(LANE_SIDECAR);
        assert!(
            !sidecar.contains("produces every verdict the guest later printed"),
            "host-verify overclaim survives"
        );
        for needle in ["returns the old VA", "parks", "veridian-specific"] {
            assert!(
                sidecar.contains(needle),
                "sidecar missing scoped claim: {needle}"
            );
        }
    }

    // === F-W25MR-REV-3 (nn): the census sweep names the
    //        exceptions.

    /// The frozen carrier's `w25rtc done:` line carries
    /// device-ambient nonzero counters (the rtc leg's
    /// loader wall-clock reads populate them every boot)
    /// and `w25mf done:` carries u64::MAX sentinel
    /// ledgers -- re-parsed off this carrier verbatim. The
    /// sidecar's sweep now scopes the zero-claim to
    /// mark-driven censuses and names both exceptions.
    #[test]
    fn corr_rev3_sibling_census_named() {
        let log = read_anchor(LOG);
        let rtc = log
            .lines()
            .find(|l| l.contains("w25rtc done:"))
            .expect("w25rtc census missing from the carrier");
        for needle in ["idx=32", "drd=30", "dwr=2", "uip=6", "bcd=19", "sts=5"] {
            assert!(rtc.contains(needle), "w25rtc field moved: {needle}");
        }
        let mf = log
            .lines()
            .find(|l| l.contains("w25mf done:"))
            .expect("w25mf census missing");
        assert!(mf.contains("18446744073709551615"), "w25mf sentinels gone");
        // The corrected sweep names both exceptions with
        // their verbatim fields.
        let sidecar = read_anchor(LANE_SIDECAR);
        assert!(sidecar.contains("w25rtc"), "w25rtc not named");
        assert!(sidecar.contains("w25mf"), "w25mf not named");
        for needle in ["idx=32", "drd=30", "18446744073709551615", "mark-driven"] {
            assert!(sidecar.contains(needle), "sidecar sweep missing {needle}");
        }
    }

    // === The defect pins stand verbatim; the review doc's
    //        findings stand verbatim and the append-only
    //        corrective addendum closes exactly the three.

    /// Every `defect_*_w25mr_rev*` pin exists verbatim in
    /// the frozen review pin file, every finding id is
    /// verbatim in the review doc, and the addendum marks
    /// exactly the three CLOSED.
    #[test]
    fn corr_defect_pins_verbatim() {
        let rev = read_anchor(REV_PIN);
        for pin in [
            "defect_m_w25mr_rev1_comm_direction_swapped",
            "defect_m_w25mr_rev2_host_verify_overclaimed",
            "defect_n_w25mr_rev3_sibling_census_zeroed",
        ] {
            assert!(rev.contains(pin), "defect pin missing: {pin}");
        }
        let doc = read_anchor(REVIEW_DOC);
        for id in ["F-W25MR-REV-1", "F-W25MR-REV-2", "F-W25MR-REV-3"] {
            assert!(doc.contains(id), "finding id missing: {id}");
        }
        let addendum = doc
            .split("## Corrective addendum (corr-w25-mremap)")
            .nth(1)
            .expect("corrective addendum missing");
        for id in ["F-W25MR-REV-1", "F-W25MR-REV-2", "F-W25MR-REV-3"] {
            assert!(addendum.contains(id), "addendum missing {id}");
        }
        assert_eq!(
            addendum.matches("CLOSED").count(),
            3,
            "the addendum must close exactly the three findings"
        );
    }

    // === Scope guard: record surfaces only -- zero
    //        production bytes; the frozen pins + impl doc +
    //        carrier + evidence untouched except the two
    //        comm record files; the review doc append-only;
    //        the impl sidecar delta confined to the three
    //        fix sites; the TRACKER delta the new END row
    //        alone; lib.rs/.gitignore add-only.

    /// The lane delta over `origin/wave1/integration`
    /// touches no `kernel/src`, `shared`, `libveridian`,
    /// `vmm_smoke`, `init`, `pm`, or `tools` bytes; the
    /// frozen review pin, impl pin, impl doc, carrier pair,
    /// suite failed lists, and the whole
    /// `kernel/logs/rev-w25-mremap/` evidence dir are
    /// byte-identical; inside `kernel/logs/w25-mremap/`
    /// only the two comm record files change; the review
    /// doc delta is append-only; the impl sidecar delta's
    /// removed lines are confined to the three fix sites
    /// (the host-verify overclaim, the census sweep's
    /// unqualified zero-claim, the inverted comm
    /// attribution + EXPECTED-RED re-flow); the TRACKER
    /// delta adds only the `| corr-w25-mremap |` END row;
    /// the lib.rs and .gitignore deltas are add-only;
    /// everything else sits on declared record surfaces.
    #[test]
    fn corr_scope_record_surfaces_only() {
        let base = merge_base();
        for dir in [
            "kernel/src",
            "shared",
            "libveridian",
            "vmm_smoke",
            "init",
            "pm",
            "tools",
        ] {
            let names = diff_names(&base, &[dir]);
            assert!(
                names.is_empty(),
                "corr lane authored {dir} bytes: {names:?}"
            );
        }
        // Frozen + evidence surfaces byte-identical.
        for p in [
            REV_PIN,
            IMPL_PIN,
            LANE_DOC,
            LOG,
            LOG_CMD,
            LANE_BASE_FAILED,
            LANE_HEAD_FAILED,
            HOST_VERIFY,
            "kernel/logs/rev-w25-mremap",
        ] {
            assert!(
                diff_names(&base, &[p]).is_empty(),
                "frozen/evidence surface edited: {p}"
            );
        }
        // Inside kernel/logs/w25-mremap/ only the two comm
        // record files change (the F-1 fix surface).
        let mut lane_logs = diff_names(&base, &["kernel/logs/w25-mremap"]);
        lane_logs.sort();
        assert_eq!(
            lane_logs,
            vec![LANE_HEAD_ONLY, LANE_HEALED],
            "unexpected w25-mremap log delta: {lane_logs:?}"
        );
        // The review doc's delta is append-only over the
        // merge base -- the findings stand verbatim.
        for l in diff_text(&base, REVIEW_DOC).lines() {
            if l.starts_with('-') && !l.starts_with("---") {
                panic!("review doc append-only violated, deleted line {l:?}");
            }
        }
        // The impl sidecar delta's removed lines are
        // confined to the three fix sites: the host-verify
        // overclaim block, the census sweep's unqualified
        // zero-claim, and the inverted comm attribution +
        // EXPECTED-RED re-flow.
        let fix_sites = [
            "host-verified",
            "mark chain",
            "produces every verdict",
            "reservation/hole",
            "MAYMOVE relocation",
            "zero-refault",
            "6.6.14-0-virt",
            "wire.",
            "print all-zero",
            "lines zeroed",
            "honest",
            "zeros:",
            "counter convention",
            "Result:",
            "comm -3",
            "ZERO head-only",
            "newly-red test",
            "records-domain",
            "quiet here",
            "per contract",
            "opposite comm direction",
            "review_bookkeeping +",
            "stage_span-family",
            "userfaultfd x2",
            "ALL 12 re-run",
            "test-threads",
            "parallel-suite",
            "flake",
            "EXPECTED-RED",
            "healed-12",
            "serial-green",
            "base-red residue",
            "integrator-owned base noise",
            "dominated by",
            "stale stage_span",
            "prior armed cell",
            "stage_span* reds",
            "Re-aim clause",
            "4067",
        ];
        for l in diff_text(&base, LANE_SIDECAR).lines() {
            if let Some(b) = l.strip_prefix('-') {
                if l.starts_with("---") {
                    continue;
                }
                assert!(
                    fix_sites.iter().any(|n| b.contains(n)),
                    "impl sidecar delta exceeded the fix sites: {b:?}"
                );
            }
        }
        // The TRACKER delta adds only this lane's END row
        // (plus the blank separator the append carries).
        for l in diff_text(&base, TRACKER).lines() {
            let body = match l.strip_prefix('+').or_else(|| l.strip_prefix('-')) {
                Some(b) if !l.starts_with("+++") && !l.starts_with("---") => b,
                _ => continue,
            };
            if body.trim().is_empty() {
                continue;
            }
            assert!(
                body.starts_with("| corr-w25-mremap |"),
                "TRACKER delta touched another row: {body:?}"
            );
        }
        // lib.rs and .gitignore deltas are add-only.
        for path in [LIB_RS, GITIGNORE] {
            for l in diff_text(&base, path).lines() {
                if l.starts_with('-') && !l.starts_with("---") {
                    panic!("{path} delta removed a line: {l:?}");
                }
            }
        }
        let declared = [
            ".gitignore",
            TRACKER,
            CORR_DOC,
            REVIEW_DOC,
            SIDECAR,
            LANE_SIDECAR,
            LIB_RS,
            SELF_RS,
            LANE_HEAD_ONLY,
            LANE_HEALED,
        ];
        for f in diff_names(&base, &["."]) {
            assert!(
                declared.contains(&f.as_str()) || f.starts_with("kernel/logs/corr-w25-mremap/"),
                "undeclared file in the lane delta: {f}"
            );
        }
    }

    // === Lane bookkeeping

    /// The corr lane's own bookkeeping: TRACK-U END row,
    /// lib.rs sorted MODS + pair-adjacent ROWS + END decl,
    /// corr doc + sidecar exist, gate evidence files
    /// exist, US-ASCII authored surfaces, the review
    /// addendum marked, and the `.gitignore` negations
    /// for the lane's gate logs.
    #[test]
    fn corr_bookkeeping() {
        let ledger = read_anchor(TRACKER);
        let last_row = ledger
            .lines()
            .rfind(|l| l.starts_with("| "))
            .expect("a ledger row");
        assert!(
            last_row.starts_with("| corr-w25-mremap |") || successor_admits(last_row),
            "the END row admits this lane"
        );
        let corr_row = tracker_row(&ledger, "corr-w25-mremap");
        assert!(!corr_row.is_empty(), "TRACK-U corr row missing");
        assert!(
            corr_row.is_ascii() && tracker_row(&ledger, "w25-mremap").is_ascii(),
            "a corrected ledger row is non-ASCII"
        );
        let lib = read_anchor(LIB_RS);
        let last_mod = lib
            .lines()
            .rfind(|l| l.trim_start().starts_with("pub mod "))
            .expect("a pub mod decl")
            .trim();
        assert!(
            last_mod == "pub mod r_corr_w25_mremap;" || successor_admits(last_mod),
            "the END decl block carries this pin"
        );
        assert!(
            lib.contains("pub mod r_corr_w25_mremap;"),
            "corr decl absent"
        );
        assert!(lib.contains("\"r_corr_w25_mremap\""), "MODS admit");
        assert!(lib.contains("\"| corr-w25-mremap |\""), "ROWS admit");
        // Sorted MODS seat: r_corr_w25_mmap_fault <
        // r_corr_w25_mremap < r_corr_w25_mount_api.
        let mine = line_idx(&lib, "\"r_corr_w25_mremap\"");
        let prev = line_idx(&lib, "\"r_corr_w25_mmap_fault\"");
        let next = line_idx(&lib, "\"r_corr_w25_mount_api\"");
        assert!(prev < mine && mine < next, "MODS insert not sorted");
        // Pair-adjacent ROWS: after | w25-mremap-rev |.
        // heal (integrator): strict +1 adjacency is
        // unsatisfiable post-union -- in-flight review rows
        // (| w25-madvise-rev |) interleave between the rev
        // row and this lane's admit; relaxed to sorted
        // after the review row (same ROWS block).
        let rev_row = line_idx(&lib, "\"| w25-mremap-rev |\"");
        let my_row = line_idx(&lib, "\"| corr-w25-mremap |\"");
        assert!(
            my_row > rev_row,
            "corr row not sorted after the review row"
        );
        assert!(anchor_path(CORR_DOC).exists(), "corr doc absent");
        assert!(anchor_path(SIDECAR).exists(), "sidecar absent");
        let corr = read_anchor(CORR_DOC);
        for id in ["F-W25MR-REV-1", "F-W25MR-REV-2", "F-W25MR-REV-3"] {
            assert!(corr.contains(id), "corr doc missing {id}");
        }
        // Whole-file ASCII on every surface this lane
        // authored or appended to (TRACKER/LIB carry
        // pre-existing non-ASCII bytes -- line-level
        // there).
        for path in [SELF_RS, CORR_DOC, REVIEW_DOC, SIDECAR, LANE_SIDECAR] {
            assert_ascii(path);
        }
        for line in lib
            .lines()
            .filter(|l| l.contains("r_corr_w25_mremap") || l.contains("corr-w25-mremap"))
        {
            assert!(line.is_ascii(), "non-ASCII corr line in lib.rs");
        }
        let rev = read_anchor(REVIEW_DOC);
        assert!(rev.contains(MARK), "review addendum unmarked");
        // The paired-suite gate logs land under
        // kernel/logs/corr-w25-mremap/ -- the .gitignore
        // negations keep them committable.
        for p in [DIFF, BASE_FAILED, HEAD_FAILED] {
            assert!(anchor_path(p).exists(), "gate evidence missing: {p}");
        }
        let gi = read_anchor(GITIGNORE);
        for needle in [
            "!kernel/logs/corr-w25-mremap/**/*.log",
            "!kernel/logs/corr-w25-mremap/**/*.txt",
        ] {
            assert!(gi.contains(needle), ".gitignore missing {needle}");
        }
    }
}
