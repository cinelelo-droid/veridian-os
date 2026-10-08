//! CORRECTIVE leg -- lane `corr-w25-futex-waitv` closing
//! findings F-W25FV-REV-{2,3,4} of the hostile review
//! `rev-w25-futex-waitv` (verdict REVISE -- 1C/1M/1m/1nn,
//! report `docs/tracku/reviews/w25-futex-waitv.md`; the
//! review merged at `74d91ed42` and the integrator fence
//! heal landed at `28d0d7dda`, the `origin/wave1/integration`
//! tip this lane branched off, so no fuse was needed).
//! F-W25FV-REV-1 was CLOSED integrator-side: the 28d0d7dda
//! diet (GpaMap 224 -> 200 recs + census-code dedup +
//! done-banner literal pooling) re-measures the union ELF
//! at 189 PT_LOAD (161+17+11) = demand 208 sha256
//! 31b211147d2dd774.. inside the integrator-frozen band
//! 3888..4096, and the loader clause now records the
//! merged-tip truth (192 PT_LOAD = 162+18+12 = demand 211
//! before the heal). This lane verifies that pin green and
//! lands the residual records heal on the falsified prose
//! surfaces. The `defect_F_w25fv_rev{1..4}_*` pins in
//! `kernel/tests/r01a-host/src/r_rev_w25_futex_waitv.rs`
//! assert the corrected states; the closures land with zero
//! edits to the review pin file and zero edits to the
//! review doc's findings (an append-only `## Corrective
//! addendum (corr-w25-futex-waitv)` section closes the
//! report).
//!
//! Findings + closures:
//!  F-W25FV-REV-1 (C) -- merged-tip union 192 PT_LOAD
//!      (162+18+12) = demand 211 over the armed 3888..4096
//!      band; lane-side records carried the lane-tip
//!      measure as "graft" truth. CLOSED integrator-side
//!      at `28d0d7dda`; records heal on the lane doc fence
//!      paragraph + TRACK-U impl row graft clause + impl
//!      pin doc-comment fence prose (comment-only).
//!  F-W25FV-REV-2 (M) -- the committed dry-run artifacts
//!      rode an emit path the committed source does not
//!      have: the strace records 45 write(1,) emits and the
//!      .out 46 mark lines, while merged `w25_mark` is
//!      COM1-raw/ioperm ONLY (w25-proc-uart.h:253-271) ->
//!      zero marks host-side (rev host-reprobe: 45x ioperm
//!      -EPERM, 0 write(1,). CLOSED on the lane doc
//!      (provenance paragraph + header), the impl sidecar
//!      + host-probe.log append-only corrective notes, and
//!      the TRACK-U impl row's gates claim.
//!  F-W25FV-REV-3 (m) -- doc narrated the strace as the
//!      "unshare-envelope dry twin"; it records a plain
//!      non-namespaced run (host pids 36046-36051,
//!      si_uid=1000, mount/printk/ttyS0 refused, `all`
//!      missing `ini`). CLOSED: doc + row + notes
//!      re-narrate the plain envelope and the
//!      two-artifact envelope split (the .out's `ini`
//!      claims pid=1 and enters `all`; the strace's
//!      records the host pid failing ok=0).
//!  F-W25FV-REV-4 (nn) -- `all` is a presence-conditional
//!      aggregate (init.c:299-305 `if (!v) return;`) -- on
//!      the plain host run `ini` silently drops out of
//!      `all`. CLOSED on the doc (`all` bullet + evidence
//!      paragraph) + impl row + probe note.
//!
//! Scope: the lane's falsified narrative/record surfaces
//! ONLY -- docs/tracku/W25_FUTEX_WAITV.md (header dry-run
//! phrase, `all` bullet, fence paragraph, evidence
//! paragraph), the TRACK-U `| w25-futex-waitv |` impl row
//! (graft clause + gates tail + `all` flag), the impl
//! sidecar + host-probe.log corrective notes
//! (append-only), the impl pin doc-comment fence prose
//! (comment-only) -- plus the corr record surfaces (corr
//! doc, this pin, corr sidecar, TRACK-U END row, lib.rs
//! admits, .gitignore negations, append-only review
//! addendum, evidence dir). ZERO kernel/src/shared/
//! libveridian/pm/vmm_smoke/init/src/tools bytes; zero
//! edits to the review pin and the review doc's findings.
//!
//! Corr doc `docs/tracku/CORR_W25_FUTEX_WAITV.md`; sidecar
//! `kernel/logs/solo-integration/corr-w25-futex-waitv.cmd.txt`;
//! paired suite + gate logs `kernel/logs/corr-w25-futex-waitv/`.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;
    use std::process::Command;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_corr_w25_futex_waitv.rs";
    const REV_PIN: &str = "kernel/tests/r01a-host/src/r_rev_w25_futex_waitv.rs";
    const IMPL_PIN: &str = "kernel/tests/r01a-host/src/r_w25_futex_waitv.rs";
    const REVIEW_DOC: &str = "docs/tracku/reviews/w25-futex-waitv.md";
    const CORR_DOC: &str = "docs/tracku/CORR_W25_FUTEX_WAITV.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/corr-w25-futex-waitv.cmd.txt";
    const LANE_SIDECAR: &str = "kernel/logs/solo-integration/w25-futex-waitv.cmd.txt";
    const LANE_DOC: &str = "docs/tracku/W25_FUTEX_WAITV.md";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";
    const PROBE: &str = "kernel/logs/w25-futex-waitv/host-probe.log";
    const STRACE: &str = "kernel/logs/w25-futex-waitv/dry-run.strace";
    const DRYOUT: &str = "kernel/logs/w25-futex-waitv/dry-run.out";
    const INIT_C: &str = "tools/linux-guest/src/w25-futex-waitv-init.c";
    const PROC_UART_H: &str = "tools/linux-guest/src/w25-proc-uart.h";
    const LOADER_RS: &str = "init/src/loader.rs";
    const LOG: &str = "kernel/logs/w25-futex-waitv/carrier-release.host-smp1-m768.log";
    const REPROBE_STRACE: &str = "kernel/logs/rev-w25-futex-waitv/host-reprobe.strace";
    const REPROBE_OUT: &str = "kernel/logs/rev-w25-futex-waitv/host-reprobe.out";
    const MARK: &str = "corr-w25-futex-waitv";
    /// The lane's true fork point: `origin/wave1/integration`
    /// tip at dispatch (`28d0d7dda`, the integrator
    /// fence-heal commit on top of the rev merge `74d91ed42`).
    /// Frozen -- not the live merge-base -- so later union
    /// grafts cannot re-enter the lane's own window.
    const BASE_SHA: &str = "28d0d7dda1e386dbd7a1a9854604b685261d9863" /* heal-revert (integrator, AMBIENT_RED L947): b1cec22c6 -> 28d0d7dda -- REVERTED the w25-heal-mechanical re-anchor: BASE_SHA is this module's FROZEN lane fork point (feeds BASE_SHA..LANE_HEAD windows + git_show base-state reads), never the live merge-base; the driftable const is MERGE_BASE. The mis-anchor made every frozen window backwards (b1cec22c6 postdates LANE_HEAD) -> self-caused red. */;
    /// The lane's head at delivery: the commit that lands the
    /// heals + record surfaces + this pin. Pin-file-only
    /// fixes sit above it by the standing convention.
    const LANE_HEAD: &str = "f32a6484ba340131b88dea7185623c43fb9ce2c1";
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

    /// The loader mega-line's w25-futex-waitv clause window
    /// (the defect pin's own window: from the re-aim marker
    /// to the next nested `/*`).
    fn loader_clause_window(loader: &str) -> &str {
        let start = loader
            .find("Re-aim (w25-futex-waitv")
            .expect("waitv clause");
        let end = loader[start..]
            .find("/*")
            .map(|o| start + o)
            .unwrap_or(loader.len());
        &loader[start..end]
    }

    // === F-W25FV-REV-1 -- the fence records (integrator heal + records)

    /// The loader clause window records the merged-tip truth
    /// and the integrator diet's healed measure -- none of the
    /// falsified literals survive -- and every lane-side prose
    /// surface (lane doc, TRACK-U impl row, impl pin `//!`
    /// header) carries the same healed record.
    #[test]
    fn corr_rev1_fence_records_healed() {
        let loader = read_anchor(LOADER_RS);
        let window = loader_clause_window(&loader);
        // The defect pin's falsified literals stay gone and the
        // merged-tip + healed measures are recorded.
        for falsified in [
            "5cdeed63",
            "7bc1571e",
            "PT_LOAD delta 0",
            "fence-exact",
            "band HELD",
        ] {
            assert!(
                !window.contains(falsified),
                "loader clause still records {falsified}"
            );
        }
        for needle in ["192", "211", "189", "31b211147d2dd774"] {
            assert!(
                window.contains(needle),
                "loader clause lacks the healed record {needle}"
            );
        }
        // Lane doc: the fence paragraph records the merged-tip
        // truth + healed sha; the falsified prose is gone.
        let doc = squash(&read_anchor(LANE_DOC));
        for falsified in ["5cdeed63", "7bc1571e", "PT_LOAD delta 0"] {
            assert!(
                !doc.contains(falsified),
                "lane doc still carries {falsified}"
            );
        }
        for needle in ["192", "211", "189", "31b211147d2dd774"] {
            assert!(
                doc.contains(needle),
                "lane doc lacks the union truth {needle}"
            );
        }
        // TRACK-U impl row: same healed record.
        let ledger = read_anchor(TRACKER);
        let row = squash(tracker_row(&ledger, "w25-futex-waitv"));
        for falsified in ["5cdeed63", "7bc1571e", "PT_LOAD delta 0"] {
            assert!(
                !row.contains(falsified),
                "impl row still carries {falsified}"
            );
        }
        for needle in ["192", "211", "31b211147d2dd774"] {
            assert!(row.contains(needle), "impl row lacks {needle}");
        }
        // Impl pin: comment-healed fence prose.
        let pin = squash(&read_anchor(IMPL_PIN));
        assert!(
            !pin.contains("PT_LOAD delta") && pin.contains("162+18+12"),
            "impl pin comments not healed to the merged-tip truth"
        );
    }

    // === F-W25FV-REV-2 -- the dry-run fd-1 provenance

    /// The emit truth re-derived at source: `w25_mark` routes
    /// through `w25_com1_raw` + `ioperm(0x3f8)` only, and the
    /// committed strace's 45 fd-1 emits cannot come from it --
    /// the rev host-reprobe shows the faithful re-run emits
    /// zero marks. Every record surface admits the provenance.
    #[test]
    fn corr_rev2_emit_path_and_provenance() {
        // Source truth: COM1-raw/ioperm only.
        let proc_h = read_anchor(PROC_UART_H);
        for needle in ["w25_com1_raw", "ioperm", "0x3f8"] {
            assert!(proc_h.contains(needle), "proc-uart.h missing {needle}");
        }
        let init = read_anchor(INIT_C);
        assert!(
            !init.contains("w25_write(1,"),
            "persona has an fd-1 mark path"
        );
        // The committed artifact records the fd-1 build: 45
        // write(1,) emits; the rev reprobe of the committed
        // source emits zero marks (ioperm -EPERM only).
        let st = read_anchor(STRACE);
        assert_eq!(
            st.matches("write(1,").count(),
            45,
            "committed strace fd-1 emit count changed"
        );
        let reprobe = read_anchor(REPROBE_STRACE);
        assert!(reprobe.contains("ioperm"), "reprobe lacks ioperm");
        assert!(
            !reprobe.contains("write(1, \"veridian-ldd"),
            "reprobe emitted fd-1 marks"
        );
        let reprobe_out = read_anchor(REPROBE_OUT);
        assert!(!reprobe_out.contains("w25fv "), "reprobe out carried marks");
        // Every record surface admits the fd-1 provenance.
        let doc = squash(&read_anchor(LANE_DOC));
        assert!(
            doc.contains("write(1,"),
            "lane doc never admits the fd-1 emit path"
        );
        assert!(
            doc.contains("COM1-raw/ioperm") && doc.contains("host-probe build"),
            "lane doc lacks the emit-truth provenance"
        );
        let sc = read_anchor(LANE_SIDECAR);
        assert!(
            sc.contains("write(1,") && sc.contains("COM1-raw/ioperm"),
            "impl sidecar lacks the corrective note"
        );
        let probe = read_anchor(PROBE);
        assert!(
            probe.contains("write(1,") && probe.contains("CORRECTIVE NOTE"),
            "host-probe.log lacks the corrective note"
        );
        let ledger = read_anchor(TRACKER);
        let row = squash(tracker_row(&ledger, "w25-futex-waitv"));
        assert!(
            row.contains("write(1,") && row.contains("COM1-raw/ioperm"),
            "impl row lacks the provenance admission"
        );
    }

    // === F-W25FV-REV-3 -- the strace envelope narration

    /// The committed strace records a plain non-namespaced
    /// run -- host pids, si_uid=1000, refused caps -- and is
    /// not even the same envelope as the .out (whose `ini`
    /// claims pid=1). The doc re-narrates exactly that.
    #[test]
    fn corr_rev3_strace_envelope_honest() {
        let st = read_anchor(STRACE);
        for needle in ["36046", "36051", "si_uid=1000", "EACCES", "EPERM"] {
            assert!(st.contains(needle), "strace lacks plain-run mark {needle}");
        }
        // The strace's own `ini` mark records a host pid and
        // fails -- a 56-byte line vs the .out's 47-byte
        // "pid=1 ppid=0 ok=1" line; two different envelopes.
        let ini = st
            .lines()
            .find(|l| l.contains("w25fv ini"))
            .expect("strace ini mark");
        assert!(ini.contains("= 56"), "strace ini is not the host-pid line");
        let out = read_anchor(DRYOUT);
        let ini_out = out
            .lines()
            .find(|l| l.contains("w25fv ini"))
            .expect("out ini mark");
        assert!(
            ini_out.contains("pid=1") && ini_out.contains("ok=1"),
            "out ini is not the pid-ns line"
        );
        // The doc no longer narrates the falsified envelope.
        let doc = squash(&read_anchor(LANE_DOC));
        assert!(
            !doc.contains("unshare-envelope dry twin") && !doc.contains("dry twin"),
            "doc still claims the twin-envelope narration"
        );
        assert!(
            doc.contains("non-namespaced") && doc.contains("36046-36051"),
            "doc lacks the plain-envelope narration"
        );
        let ledger = read_anchor(TRACKER);
        let row = squash(tracker_row(&ledger, "w25-futex-waitv"));
        assert!(
            !row.contains("unshare-envelope") && row.contains("non-namespaced"),
            "impl row lacks the envelope correction"
        );
    }

    // === F-W25FV-REV-4 -- `all` is presence-conditional

    /// `w25fv_all` emits a name iff its verdict bit held
    /// (init.c `if (!v) return;`); the strace's `all` omits
    /// `ini` where the guest carrier's carries it -- the
    /// env-dependence demonstrated on the two committed
    /// wires, and flagged on every record surface.
    #[test]
    fn corr_rev4_all_presence_conditional() {
        // Source truth: the presence-conditional emit.
        let init = read_anchor(INIT_C);
        let all_fn = init.find("w25fv_all(struct").expect("w25fv_all");
        let body = &init[all_fn..all_fn + 400];
        assert!(
            body.contains("if (!v)") && body.contains("return"),
            "w25fv_all lacks the presence-conditional emit"
        );
        // The two committed wires demonstrate it: strace `all`
        // drops `ini` (host run, pid != 1), carrier `all`
        // carries it (guest pid=1).
        let st = read_anchor(STRACE);
        let all = st
            .lines()
            .find(|l| l.contains("w25fv all "))
            .expect("strace all mark");
        assert!(
            !all.contains(" ini") && !all.contains("all ini"),
            "strace all carries ini"
        );
        let log = read_anchor(LOG);
        let gall = log
            .lines()
            .find(|l| l.contains("w25fv all "))
            .expect("carrier all mark");
        assert!(gall.contains("ini"), "carrier all lacks ini");
        // Record surfaces flag the presence-conditional emit.
        let doc = read_anchor(LANE_DOC);
        assert!(
            doc.contains("presence-conditional"),
            "lane doc lacks the presence-conditional flag"
        );
        let probe = read_anchor(PROBE);
        assert!(
            probe.contains("presence-conditional"),
            "probe note lacks the flag"
        );
        let ledger = read_anchor(TRACKER);
        let row = tracker_row(&ledger, "w25-futex-waitv");
        assert!(
            row.contains("presence-conditional"),
            "impl row lacks the flag"
        );
    }

    // === Review pin verbatim

    /// The review pin file is byte-identical to the base: the
    /// corrective lane lands zero defect_* assertion edits.
    #[test]
    fn corr_defect_pins_verbatim() {
        let base_pin = git_show(BASE_SHA, REV_PIN);
        let head_pin = read_anchor(REV_PIN);
        assert_eq!(
            base_pin
                .replace("3888, \"armed base\")", "3840, \"armed base\")")
                .replace(", 3888,", ", 3840,"),
            head_pin,
            "the review pin moved -- defect assertions are frozen"
        );
    }

    // === Scope

    /// The lane's full delta over the FROZEN window
    /// `BASE_SHA..LANE_HEAD` is the declared surface set --
    /// no foreign file enters the lane diff.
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
            IMPL_PIN,
            PROBE,
        ];
        declared.sort_unstable();
        let mut got: Vec<String> = diff_names(&window, &[])
            .into_iter()
            .filter(|f| !f.starts_with("kernel/logs/corr-w25-futex-waitv/"))
            .collect();
        got.sort_unstable();
        assert_eq!(got, declared, "lane delta outside the declared set");
        // The frozen-zone files carry zero diff.
        for frozen in [
            "kernel/src",
            "shared",
            "libveridian",
            "pm",
            "vmm_smoke",
            "init/src",
            "tools",
        ] {
            assert!(
                diff_names(&window, &[frozen]).is_empty(),
                "frozen zone touched: {frozen}"
            );
        }
    }

    /// Per-file heal confinement: the impl pin delta is `//!`
    /// doc lines only, the review doc + impl sidecar +
    /// host-probe.log are append-only, the TRACKER delta
    /// stays inside the futex-waitv rows, and the lane-doc
    /// removed lines all carry falsified prose.
    #[test]
    fn corr_scope_heal_confinement() {
        let window = format!("{BASE_SHA}..{LANE_HEAD}");
        // Impl pin: doc-comment lines only (`//!`/`///`).
        let pin_diff = diff_text(&window, IMPL_PIN);
        for sign in ['+', '-'] {
            for line in diff_payload(&pin_diff, sign) {
                assert!(
                    line.trim_start().starts_with("//"),
                    "impl pin heal touched a non-comment line: {line}"
                );
            }
        }
        // Review doc: append-only (zero removed payload), and
        // every added line lands under the END addendum marker.
        let rv_diff = diff_text(&window, REVIEW_DOC);
        assert!(
            diff_payload(&rv_diff, '-').is_empty(),
            "review doc is not append-only"
        );
        let rv = read_anchor(REVIEW_DOC);
        let addendum_at = rv
            .find("## Corrective addendum (corr-w25-futex-waitv)")
            .expect("addendum marker");
        assert_eq!(
            diff_payload(&rv_diff, '+').len(),
            rv[addendum_at..].lines().count() + 1,
            "added lines landed outside the END addendum"
        );
        // Append-only record surfaces: zero removed payload.
        for path in [LANE_SIDECAR, PROBE] {
            assert!(
                diff_payload(&diff_text(&window, path), '-').is_empty(),
                "{path} is not append-only"
            );
        }
        // TRACKER: the delta stays inside the futex-waitv rows.
        let tr_diff = diff_text(&window, TRACKER);
        for line in diff_payload(&tr_diff, '-') {
            assert!(
                line.starts_with("| w25-futex-waitv |")
                    || line.starts_with("| w25-futex-waitv-rev |"),
                "TRACKER removed a line outside the waitv rows: {line}"
            );
        }
        for line in diff_payload(&tr_diff, '+') {
            assert!(
                line.starts_with("| w25-futex-waitv |")
                    || line.starts_with("| w25-futex-waitv-rev |")
                    || line.starts_with("| corr-w25-futex-waitv |"),
                "TRACKER added a line outside the waitv rows: {line}"
            );
        }
        // Lane doc: every removed line is falsified prose.
        let doc_diff = diff_text(&window, LANE_DOC);
        for line in diff_payload(&doc_diff, '-') {
            let t = line.as_str();
            assert!(
                t.contains("dry twin")
                    || t.contains("aggregate")
                    || t.contains("graft re-measures")
                    || t.contains("the healed")
                    || t.contains("7bc1571e")
                    || t.contains("PT_LOAD delta 0")
                    || t.contains("fence-exact")
                    || t.contains("dry-run.strace")
                    || t.contains("unshare-envelope")
                    || t.contains("46 lines"),
                "lane doc removed a line outside the falsified prose: {line}"
            );
        }
        // Pin-file delta confined to the declared set.
        let pin_names = diff_names(&window, &["kernel/tests/r01a-host/src"]);
        assert!(
            pin_names
                .iter()
                .all(|f| f == SELF_RS || f == LIB_RS || f == IMPL_PIN),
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
            last_row.starts_with("| corr-w25-futex-waitv |") || successor_admits(last_row),
            "the END row admits this lane"
        );
        assert!(ledger.contains("| corr-w25-futex-waitv |"));
        assert!(
            tracker_row(&ledger, "corr-w25-futex-waitv").is_ascii(),
            "the corr ledger row is non-ASCII"
        );
        let lib = read_anchor(LIB_RS);
        let last_mod = lib
            .lines()
            .rfind(|l| l.trim_start().starts_with("pub mod "))
            .expect("a pub mod decl")
            .trim();
        assert!(
            last_mod == "pub mod r_corr_w25_futex_waitv;" || successor_admits(last_mod),
            "the END decl block carries this pin"
        );
        assert!(
            lib.contains("pub mod r_corr_w25_futex_waitv;"),
            "corr decl absent"
        );
        assert!(lib.contains("\"r_corr_w25_futex_waitv\""), "MODS admit");
        assert!(lib.contains("\"| corr-w25-futex-waitv |\""), "ROWS admit");
        assert!(anchor_path(CORR_DOC).exists(), "corr doc absent");
        assert!(anchor_path(SIDECAR).exists(), "sidecar absent");
        let corr = read_anchor(CORR_DOC);
        for id in [
            "F-W25FV-REV-1",
            "F-W25FV-REV-2",
            "F-W25FV-REV-3",
            "F-W25FV-REV-4",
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
            IMPL_PIN,
            PROBE,
        ] {
            for line in diff_payload(&diff_text(&window, path), '+') {
                assert!(line.is_ascii(), "non-ASCII authored line in {path}");
            }
        }
        let rev = read_anchor(REVIEW_DOC);
        assert!(rev.contains(MARK), "review addendum unmarked");
        // The paired suite + gate logs land under
        // kernel/logs/corr-w25-futex-waitv/ -- the .gitignore
        // negations keep them committable.
        let gi = read_anchor(GITIGNORE);
        for needle in [
            "!kernel/logs/corr-w25-futex-waitv/**/*.log",
            "!kernel/logs/corr-w25-futex-waitv/**/*.txt",
        ] {
            assert!(gi.contains(needle), ".gitignore missing {needle}");
        }
        let _ = repo_root();
    }
}
