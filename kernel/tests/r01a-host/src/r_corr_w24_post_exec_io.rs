//! CORRECTIVE leg -- lane `corr-w24-post-exec-io` closing the
//! six findings of the hostile review `rev-w24-post-exec-io`
//! (verdict REVISE -- 0c/0M/4m/2n, report
//! `docs/reviews/REVIEW-W24-POST-EXEC-IO.md`). The
//! `defect_*_w24pei_rev*` pins in
//! kernel/tests/r01a-host/src/r_rev_w24_post_exec_io.rs assert
//! the corrected states and flip green on this tree with zero
//! edits to the review file and zero edits to the review doc's
//! findings (append-only corrective addendum). All six findings
//! are committed-evidence narration class -- wrong counts and
//! one carrier-fact attribution on the frozen bytes -- so all
//! six close by doc-naming on `docs/tracku/W24_POST_EXEC_IO.md`
//! plus the lane's TRACK-U row (the declared records domain);
//! the mechanism was never in doubt (the review re-derived it
//! verbatim sound and all three refutation targets survive).
//!
//!  F-W24PEI-REV-1 (m) -- "exactly 41 counted exits ...
//!      advancing userspace rips" is falsified: the
//!      commit-to-hlt window carries 42 `reason=0x0` exits,
//!      41 at userspace rips plus one CPL0 #PF at kernel rip
//!      `0xffffffff822ac270` (`err=0x2`). Doc + TRACK-U now
//!      name the real count and the kernel-rip exit.
//!  F-W24PEI-REV-2 (m) -- "32 `w24 reirq` prints inside the
//!      canonical bound's own exit window" + "con `v=0x22`
//!      x8" falsified: 29 reposts sit inside the bound park +
//!      3 in an early pre-conprobe park, and con reposted
//!      `v=0x21` x1 + `v=0x22` x7. Doc + TRACK-U now name the
//!      true census.
//!  F-W24PEI-REV-3 (m) -- "the `cf9rst` exec line arrived
//!      byte-garbled" on the BROKEN runs falsified: the probe
//!      carrier carries NO cf9 exec line at all (the garbled
//!      remnant is release-carrier-only, :344689); the
//!      dead-park starved the shell pipeline before the door
//!      exec was emitted. The doc now names the non-arrival.
//!  F-W24PEI-REV-4 (m) -- TRACK-U "`w21 conprobe done` x2"
//!      falsified: the release carrier prints it exactly once
//!      (gen-1; gen-2 froze mid-dump). The row now names x1 /
//!      gen-1-only.
//!  F-W24PEI-REV-5 (n) -- "Block i/o kept retiring across the
//!      reset" elided the one errored gen-2 queue submission
//!      (`w11 svc err` at :344751). The doc now names it.
//!  F-W24PEI-REV-6 (n) -- "Device enumeration intact on both
//!      gens" cited `present:` lines that exist only on gen-1
//!      (all five at :12594-12598). The doc now scopes them
//!      gen-1-only and marks gen-2 activity-evidenced.
//!
//! No corrective carrier re-run is owed: every byte the
//! findings cite is already on the two committed carriers
//! (`kernel/logs/w24-post-exec-io/carrier-probe.host-smp1-m768.log`
//! + `carrier-release.host-smp1-m768.log`), so the committed
//! carriers stay the runtime evidence under the frozen pins and
//! each correction's obligation is re-derived host-side below.
//! Zero kernel/src/shared/init/libveridian/tools/vmm_smoke
//! bytes.
//!
//! Corr doc `docs/tracku/CORR_W24_POST_EXEC_IO.md`; sidecar
//! `kernel/logs/solo-integration/corr-w24-post-exec-io.cmd.txt`;
//! gate logs `kernel/logs/corr-w24-post-exec-io/`.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;
    use std::process::Command;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_corr_w24_post_exec_io.rs";
    const REV_PIN: &str = "kernel/tests/r01a-host/src/r_rev_w24_post_exec_io.rs";
    const REVIEW_DOC: &str = "docs/reviews/REVIEW-W24-POST-EXEC-IO.md";
    const CORR_DOC: &str = "docs/tracku/CORR_W24_POST_EXEC_IO.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/corr-w24-post-exec-io.cmd.txt";
    const LANE_DOC: &str = "docs/tracku/W24_POST_EXEC_IO.md";
    const LANE_SIDECAR: &str = "kernel/logs/solo-integration/w24-post-exec-io.cmd.txt";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";
    const CARRIER_LOG: &str = "kernel/logs/w24-post-exec-io/carrier-release.host-smp1-m768.log";
    const PROBE_LOG: &str = "kernel/logs/w24-post-exec-io/carrier-probe.host-smp1-m768.log";
    const MARK: &str = "corr-w24-post-exec-io";

    /// Line-numbered (0-based) matches of `needle` in `src`.
    fn line_hits(src: &str, needle: &str) -> Vec<usize> {
        src.lines()
            .enumerate()
            .filter(|(_, l)| l.contains(needle))
            .map(|(i, _)| i)
            .collect()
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

    /// `git diff --name-only <base>..HEAD -- <paths...>`.
    fn diff_names(base: &str, paths: &[&str]) -> Vec<String> {
        let range = format!("{base}..HEAD");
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

    /// The TRACK-U row text for `label` (single-line rows).
    fn tracku_row<'a>(tracker: &'a str, label: &str) -> &'a str {
        tracker.lines().find(|l| l.starts_with(label)).unwrap_or("")
    }

    // === F-W24PEI-REV-1: the commit-to-hlt storm is 42 exits,
    //     41 userspace rips + one kernel-rip #PF -- named ===

    /// Re-derived on the frozen probe carrier: between the
    /// `vec=0x25` commit (`exits=60025 ok=1`) and the parking
    /// hlt at `rip=0xffffffff822b56ce` there are 42 `reason=0x0`
    /// exits -- 41 at userspace rips plus one at kernel rip
    /// `0xffffffff822ac270` (a CPL0 #PF, `err=0x2`). The
    /// corrected lane doc + TRACK-U row name the real count and
    /// the kernel-rip exit; "exactly 41" is gone from both.
    #[test]
    fn corr_rev1_storm_42_and_kernel_rip_named() {
        // Carrier re-derivation: the window census.
        let log = read_anchor(PROBE_LOG);
        let commit = *line_hits(&log, "w10 inject vec=0x25 exits=60025 ok=1")
            .last()
            .expect("the 0x25 commit print missing");
        let hlt = line_hits(&log, "VM-exit reason=0xc")
            .into_iter()
            .filter(|&i| log.lines().nth(i).unwrap_or("").contains("822b56ce"))
            .last()
            .expect("the parking hlt missing");
        let storms: Vec<&str> = log
            .lines()
            .skip(commit + 1)
            .take(hlt - commit - 1)
            .filter(|l| l.contains("VM-exit reason=0x0"))
            .collect();
        assert_eq!(storms.len(), 42, "storm-exit census drifted");
        assert_eq!(
            storms
                .iter()
                .filter(|l| !l.contains("rip=0xffffffff"))
                .count(),
            41,
            "userspace-rip share drifted"
        );
        assert_eq!(
            storms
                .iter()
                .filter(|l| l.contains("rip=0xffffffff822ac270"))
                .count(),
            1,
            "the kernel-rip #PF count drifted"
        );
        // FIXED surfaces: the doc + row name 42 and the
        // kernel-rip exit; neither still claims "exactly 41".
        let doc = read_anchor(LANE_DOC);
        assert!(
            !doc.contains("exactly 41"),
            "lane doc still claims exactly 41"
        );
        assert!(
            doc.contains("42 counted exits") && doc.contains("0xffffffff822ac270"),
            "lane doc does not name the 42-exit census + kernel-rip site"
        );
        let tracker = read_anchor(TRACKER);
        let row = tracku_row(&tracker, "| w24-post-exec-io |");
        assert!(
            !row.contains("exactly 41"),
            "TRACK-U row still claims exactly 41"
        );
        assert!(
            row.contains("42 `reason=0x0`") && row.contains("0xffffffff822ac270"),
            "TRACK-U row does not name the 42-exit census + kernel-rip site"
        );
    }

    // === F-W24PEI-REV-2: the repost census split (29 bound-park
    //     + 3 early-park) and the true con vector mix named ===

    /// Re-derived on the frozen release carrier: 32 `w24 reirq`
    /// prints total -- blk x8 `v=0x25`, net x8 `v=0x29`, rng x8
    /// `v=0x24`, con x8 = `v=0x21` x1 + `v=0x22` x7 -- 29 inside
    /// the canonical bound's own park (after `w21 conprobe
    /// done`) and 3 in an early pre-conprobe park. The corrected
    /// doc + row name the split and the true con vectors;
    /// neither still parks all 32 inside the bound window or
    /// claims con `v=0x22` x8.
    #[test]
    fn corr_rev2_reirq_split_and_con_vectors_named() {
        // Carrier re-derivation: the census split.
        let log = read_anchor(CARRIER_LOG);
        let reirq = line_hits(&log, "w24 reirq");
        assert_eq!(reirq.len(), 32, "reirq census drifted");
        let lines: Vec<&str> = log.lines().collect();
        for (dev, vec, want) in [
            ("blk", "v=0x25", 8usize),
            ("net", "v=0x29", 8),
            ("rng", "v=0x24", 8),
            ("con", "v=0x21", 1),
            ("con", "v=0x22", 7),
        ] {
            let got = reirq
                .iter()
                .filter(|&&i| {
                    lines[i].contains(&format!("w24 reirq {dev}")) && lines[i].contains(vec)
                })
                .count();
            assert_eq!(got, want, "reirq {dev} {vec} census drifted");
        }
        let conprobe = *line_hits(&log, "w21 conprobe done")
            .first()
            .expect("conprobe done missing");
        let early = reirq.iter().filter(|&&i| i < conprobe).count();
        let late = reirq.iter().filter(|&&i| i > conprobe).count();
        assert_eq!((early, late), (3, 29), "park split drifted");
        // FIXED surfaces: the doc names the early park and the
        // con `v=0x21` repost; the row drops the bound-window
        // framing and names the true con mix.
        let doc = read_anchor(LANE_DOC);
        assert!(
            doc.contains("early pre-conprobe park"),
            "lane doc does not name the early park"
        );
        assert!(
            doc.contains("v=0x21"),
            "lane doc does not name the con v=0x21 repost"
        );
        let tracker = read_anchor(TRACKER);
        let row = tracku_row(&tracker, "| w24-post-exec-io |");
        assert!(
            !row.contains("fired inside the canonical bound window"),
            "TRACK-U row still claims 32 prints inside the bound window"
        );
        assert!(
            row.contains("v=0x21") && row.contains("early pre-conprobe park"),
            "TRACK-U row does not name the split + con v=0x21"
        );
    }

    // === F-W24PEI-REV-3: the cf9rst exec never arrived on the
    //     broken runs -- the garble is release-only ===

    /// Re-derived on the frozen carriers: the probe carrier
    /// carries ZERO `cf9rst`/`w21ctf9`/`can't access`/`w21rst
    /// door` lines -- no cf9 exec line ever arrived on the
    /// broken run (the dead-park starved the shell pipeline
    /// before the door exec was emitted), and the garbled
    /// remnant is release-carrier-only (:344689). The corrected
    /// doc names the non-arrival and scopes the remnant.
    #[test]
    fn corr_rev3_probe_exec_never_arrived_named() {
        // Carrier re-derivation: no exec line on the probe
        // carrier; the garbled remnant is release-only.
        let probe = read_anchor(PROBE_LOG);
        for needle in ["cf9rst", "w21ctf9", "can't access", "w21rst door"] {
            assert_eq!(
                line_hits(&probe, needle).len(),
                0,
                "probe carrier carries a cf9 exec line: {needle}"
            );
        }
        let release = read_anchor(CARRIER_LOG);
        assert_eq!(
            line_hits(&release, "can't access w21ctf9").len(),
            1,
            "release remnant census drifted"
        );
        // FIXED surface: the doc names the non-arrival and
        // scopes the garbled remnant to the release carrier.
        let doc = read_anchor(LANE_DOC);
        assert!(
            doc.contains("never arrived"),
            "lane doc does not name the exec's non-arrival"
        );
        assert!(
            !doc.contains("arrived byte-garbled"),
            "lane doc still attributes a garbled arrival to the broken runs"
        );
        assert!(
            doc.contains("release-carrier-only"),
            "lane doc does not scope the remnant to the release carrier"
        );
    }

    // === F-W24PEI-REV-4: conprobe done printed once (gen-1);
    //     the row names x1 ===

    /// Re-derived on the frozen release carrier: `w21 conprobe
    /// done` prints exactly once, BEFORE `SYS_VM_RESET gen=1` --
    /// gen-1 only; gen-2 froze mid-dump and never printed it.
    /// The corrected TRACK-U row names x1/gen-1.
    #[test]
    fn corr_rev4_conprobe_done_x1_named() {
        let log = read_anchor(CARRIER_LOG);
        let hits = line_hits(&log, "w21 conprobe done");
        assert_eq!(hits.len(), 1, "conprobe-done census drifted");
        let reset = *line_hits(&log, "SYS_VM_RESET gen=1")
            .first()
            .expect("gen-1 reset missing");
        assert!(hits[0] < reset, "the conprobe print is not gen-1");
        // FIXED surface: the row names x1 / gen-1.
        let tracker = read_anchor(TRACKER);
        let row = tracku_row(&tracker, "| w24-post-exec-io |");
        assert!(
            !row.contains("conprobe done` x2"),
            "TRACK-U row still claims conprobe done x2"
        );
        assert!(
            row.contains("conprobe done` x1") && row.contains("gen-1"),
            "TRACK-U row does not name x1 / gen-1"
        );
    }

    // === F-W24PEI-REV-5: the gen-2 `w11 svc err` named ===

    /// Re-derived on the frozen release carrier: exactly one
    /// `w11 svc err` exists, gen-2, and it is the FIRST `w11
    /// svc` line after the gen-1 reset commit (:344751, the
    /// first svc attempt after `SYS_VM_RESET gen=1` at :344734).
    /// The corrected doc names the errored submission.
    #[test]
    fn corr_rev5_gen2_svc_err_named() {
        let log = read_anchor(CARRIER_LOG);
        let reset = *line_hits(&log, "SYS_VM_RESET gen=1")
            .first()
            .expect("gen-1 reset missing");
        let errs = line_hits(&log, "w11 svc err");
        assert_eq!(errs.len(), 1, "svc err census drifted");
        assert!(errs[0] > reset, "svc err is not gen-2");
        let first_svc = line_hits(&log, "w11 svc")
            .into_iter()
            .find(|&i| i > reset)
            .expect("no gen-2 svc line");
        assert_eq!(
            first_svc, errs[0],
            "the gen-2 svc err is not the first post-reset svc"
        );
        // FIXED surface: the doc names the errored submission
        // and its site.
        let doc = read_anchor(LANE_DOC);
        assert!(
            doc.contains("svc err"),
            "lane doc still elides the gen-2 `w11 svc err`"
        );
        assert!(
            doc.contains("344751"),
            "lane doc does not name the errored svc's site"
        );
    }

    // === F-W24PEI-REV-6: the `present:` lines scoped gen-1 ===

    /// Re-derived on the frozen release carrier: all five
    /// `present: pci` lines sit BEFORE `SYS_VM_RESET gen=1`
    /// (:12594-12598) -- gen-1 only; gen-2's intactness is
    /// activity-evidenced (irq injects + svc traffic + re-armed
    /// feeds), not line-evidenced. The corrected doc scopes the
    /// cited lines to gen-1 and names gen-2's evidence class.
    #[test]
    fn corr_rev6_present_lines_scoped_gen1() {
        let log = read_anchor(CARRIER_LOG);
        let reset = *line_hits(&log, "SYS_VM_RESET gen=1")
            .first()
            .expect("gen-1 reset missing");
        let present = line_hits(&log, "present: pci");
        assert_eq!(present.len(), 5, "present-line census drifted");
        assert!(
            present.iter().all(|&i| i < reset),
            "a present: line printed on gen-2"
        );
        // FIXED surface: the doc scopes the cited evidence to
        // gen-1 and names gen-2's activity-evidenced class.
        let doc = read_anchor(LANE_DOC);
        assert!(
            !doc.contains("intact on both gens"),
            "lane doc still cites the present: lines as both-gens"
        );
        assert!(
            doc.contains("gen-1 only") && doc.contains("activity-evidenced"),
            "lane doc does not scope the enumeration evidence"
        );
    }

    // === defect pins + addendum ===

    /// The six `defect_*_w24pei_rev*` pins are present verbatim
    /// in the frozen review file, the six finding ids are named
    /// in the review doc, and the corrective addendum closes
    /// exactly the six findings.
    #[test]
    fn corr_defect_pins_verbatim() {
        let rev = &read_anchor(REV_PIN);
        let doc = &read_anchor(REVIEW_DOC);
        for pin in [
            "defect_m_w24pei_rev1_exit_count_off_by_one",
            "defect_m_w24pei_rev2_reirq_window_and_con_vector",
            "defect_m_w24pei_rev3_probe_run_garble_never_arrived",
            "defect_m_w24pei_rev4_conprobe_done_x1",
            "defect_n_w24pei_rev5_gen2_svc_err_unnamed",
            "defect_n_w24pei_rev6_present_lines_gen1_only",
        ] {
            assert!(
                rev.contains(pin),
                "defect pin {pin} absent from the frozen review file"
            );
        }
        for id in [
            "F-W24PEI-REV-1",
            "F-W24PEI-REV-2",
            "F-W24PEI-REV-3",
            "F-W24PEI-REV-4",
            "F-W24PEI-REV-5",
            "F-W24PEI-REV-6",
        ] {
            assert!(doc.contains(id), "finding {id} absent from review doc");
        }
        // The review doc's addendum is append-only at END --
        // the LAST marked section closes exactly the six
        // findings.
        let addendum = doc
            .rsplit("## Corrective addendum (corr-w24-post-exec-io)")
            .next()
            .expect("corrective addendum");
        assert_eq!(
            addendum.matches("CLOSED").count(),
            6,
            "addendum must close exactly the six findings"
        );
    }

    // === scope ===

    /// The lane closes the findings by doc-naming only: the
    /// lane's delta vs the integration base carries zero
    /// `kernel/src`/`shared`/`init`/`libveridian`/`tools`/
    /// `vmm_smoke/src` bytes, and the frozen review pin file is
    /// zero-diff.
    #[test]
    fn corr_scope_is_records_domain() {
        let base = merge_base();
        assert!(!base.is_empty(), "merge-base empty");
        let names = diff_names(
            &base,
            &[
                "kernel/src",
                "shared",
                "init",
                "libveridian",
                "tools",
                "vmm_smoke/src",
            ],
        );
        assert!(
            names.is_empty(),
            "corr lane authored production bytes: {names:?}"
        );
        let frozen = diff_names(&base, &[REV_PIN]);
        assert!(
            frozen.is_empty(),
            "the frozen review pin file was edited: {frozen:?}"
        );
    }

    // === bookkeeping ===

    /// TRACK-U END row + lib.rs END decl + sorted admits + corr
    /// doc + sidecar + gate-log .gitignore negations all
    /// present; US-ASCII on this file, the corr doc, the review
    /// doc, the corrected lane doc/sidecar, this lane's
    /// sidecar, and the corrected TRACK-U row.
    #[test]
    fn corr_bookkeeping() {
        let ledger = read_anchor(TRACKER);
        let last_row = ledger
            .lines()
            .rfind(|l| l.starts_with("| "))
            .expect("a ledger row");
        assert!(
            last_row.starts_with("| corr-w24-post-exec-io |") || successor_admits(last_row),
            "the END row admits this lane"
        );
        assert!(ledger.contains("| corr-w24-post-exec-io |"));
        assert!(
            tracku_row(&ledger, "| w24-post-exec-io |").is_ascii(),
            "the corrected impl ledger row is non-ASCII"
        );
        let lib = read_anchor(LIB);
        let last_mod = lib
            .lines()
            .rfind(|l| l.trim_start().starts_with("pub mod "))
            .expect("a pub mod decl")
            .trim();
        assert!(
            last_mod == "pub mod r_corr_w24_post_exec_io;" || successor_admits(last_mod),
            "the END decl block carries this pin"
        );
        assert!(
            lib.contains("pub mod r_corr_w24_post_exec_io;"),
            "corr decl absent"
        );
        assert!(lib.contains("\"r_corr_w24_post_exec_io\""), "MODS admit");
        assert!(lib.contains("\"| corr-w24-post-exec-io |\""), "ROWS admit");
        assert!(anchor_path(CORR_DOC).exists(), "corr doc absent");
        assert!(anchor_path(SIDECAR).exists(), "sidecar absent");
        let corr = read_anchor(CORR_DOC);
        for id in [
            "F-W24PEI-REV-1",
            "F-W24PEI-REV-2",
            "F-W24PEI-REV-3",
            "F-W24PEI-REV-4",
            "F-W24PEI-REV-5",
            "F-W24PEI-REV-6",
        ] {
            assert!(corr.contains(id), "corr doc missing {id}");
        }
        // The gate logs land under
        // kernel/logs/corr-w24-post-exec-io/ -- the .gitignore
        // negations keep them committable.
        let gi = read_anchor(GITIGNORE);
        for needle in [
            "!kernel/logs/corr-w24-post-exec-io/**/*.log",
            "!kernel/logs/corr-w24-post-exec-io/**/*.txt",
        ] {
            assert!(gi.contains(needle), ".gitignore missing {needle}");
        }
        for path in [
            SELF_RS,
            CORR_DOC,
            REVIEW_DOC,
            LANE_DOC,
            LANE_SIDECAR,
            SIDECAR,
        ] {
            assert!(read_anchor(path).is_ascii(), "non-ASCII in {path}");
        }
        let rev = read_anchor(REVIEW_DOC);
        assert!(rev.contains(MARK), "review addendum unmarked");
    }
}
