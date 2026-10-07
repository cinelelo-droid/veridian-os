//! CORRECTIVE leg -- lane `corr-w25-rseq` closing the four
//! findings of the hostile review `rev-w25-rseq` (verdict
//! REVISE -- 0C/0M/0m/4nn, report
//! `docs/tracku/reviews/w25-rseq.md`; the review merged at
//! `cc060b11e` on `wave1/integration` and this lane branched
//! off `origin/wave1/integration` tip `39d200e79` -- the tip
//! carrying that merge plus the integrator census heal
//! `39d200e79`, so no fuse was needed). All four findings are
//! record-surface mechanism mislabels -- nothing in the
//! measured contract was falsified: every wire verdict the
//! comments annotate is honest (the len-64 child register
//! `g64=0`, the `reg rc=0` door, `usg rc=-1`, the `cpu`
//! readback all stand verbatim on the committed carrier).
//! The findings: init.c + uart.h + host-probe.log recorded
//! "len!=32 needs 32-align" (F-W25RQ-REV-1 -- upstream rseq.c
//! :417-419 needs only `__alignof__(*rseq)`=8 alignment plus
//! len>=28 for len!=32; the 32-align necessity exists only
//! for len==32 and on the Ubuntu host tree, a third
//! kernel-tree divergence); init.c recorded "CONFIG_RSEQ is
//! def_bool -- no config byte that can absent the door"
//! (F-W25RQ-REV-2 -- upstream init/Kconfig :1761 is
//! `config RSEQ bool ... if EXPERT; default y` and
//! sys_ni.c's COND_SYSCALL(rseq) provides the -ENOSYS
//! fallback, so the door CAN be compiled out; the wire's
//! rc=0 proves it enabled in THIS build); the lane doc +
//! init.c + the impl pin claimed the man page understates
//! usg's EPERM / groups it under EINVAL (F-W25RQ-REV-3 --
//! the rseq(2) man page documents EPERM verbatim for the
//! unregister sig mismatch; EPERM does fire undocumented on
//! the already-registered wrong-sig re-register door, but
//! that is not the door the record cited); and uart.h +
//! init.c recorded "tcache must be NULL" (F-W25RQ-REV-4 --
//! kernel/sys.c :2730 names getcpu's third arg `unused`;
//! the kernel ignores it outright, the review's host probe
//! passing 0xdeadbeef). The frozen `defect_n_w25rq_rev*`
//! pins in `kernel/tests/r01a-host/src/r_rev_w25_rseq.rs`
//! assert the corrected states on the record surfaces; this
//! module re-derives the healed states host-side: the
//! honest wire verdicts are re-read on the committed
//! carrier, the corrected mechanisms are re-named on every
//! cited surface, and every falsified literal is gone from
//! every surface the defect pins scan. Zero edits to the
//! review pin file, the frozen carrier pair, the rev
//! sidecar + evidence dirs, and the review doc's findings
//! (an append-only `## Corrective addendum (corr-w25-rseq)`
//! section closes the report); the lane touches only
//! record surfaces + `/* */` comments + `#` log-header
//! comments + the impl pin's `//` comment.
//!
//! Findings + closures:
//!  F-W25RQ-REV-1 (nn) -- the len!=32 alignment
//!      overstatement (init.c :97-98, uart.h :40-41,
//!      host-probe.log :9-11). CLOSED: every surface now
//!      records `__alignof__(*rseq)`=8 as the len!=32
//!      alignment floor (+ len>=28) and attributes the
//!      stricter 32-align to the Ubuntu host tree; both
//!      falsified literals are gone from all three
//!      surfaces.
//!  F-W25RQ-REV-2 (nn) -- the def_bool / no-config-byte
//!      claim (init.c :100-102). CLOSED: init.c records
//!      `config RSEQ bool ... if EXPERT; default y` +
//!      COND_SYSCALL(rseq) ENOSYS fallback; both falsified
//!      literals gone.
//!  F-W25RQ-REV-3 (nn) -- the man-page understatement
//!      claim on the usg door (doc :125, init.c :54-55 +
//!      :386-387, impl pin :532-533). CLOSED: every surface
//!      now cites the rseq(2) man page's verbatim EPERM
//!      entry for unregister sig mismatch (init.c's door
//!      comment re-scopes the undocumented-EPERM nuance to
//!      the already-registered wrong-sig re-register door,
//!      which is the door the nuance belongs to); all four
//!      falsified literals gone from all three surfaces.
//!  F-W25RQ-REV-4 (nn) -- the tcache-must-be-NULL claim
//!      (uart.h :124-125, init.c :334-335). CLOSED: both
//!      surfaces name getcpu's third arg `unused` -- the
//!      kernel ignores it outright (probe-verified with a
//!      garbage arg); both falsified literals gone.
//!
//! Corr doc `docs/tracku/CORR_W25_RSEQ.md`; sidecar
//! `kernel/logs/solo-integration/corr-w25-rseq.cmd.txt`;
//! gate logs `kernel/logs/corr-w25-rseq/`.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;
    use std::process::Command;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_corr_w25_rseq.rs";
    const REV_PIN: &str = "kernel/tests/r01a-host/src/r_rev_w25_rseq.rs";
    const IMPL_PIN: &str = "kernel/tests/r01a-host/src/r_w25_rseq.rs";
    const REVIEW_DOC: &str = "docs/tracku/reviews/w25-rseq.md";
    const CORR_DOC: &str = "docs/tracku/CORR_W25_RSEQ.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/corr-w25-rseq.cmd.txt";
    const LANE_SIDECAR: &str = "kernel/logs/solo-integration/w25-rseq.cmd.txt";
    const REV_SIDECAR: &str = "kernel/logs/solo-integration/rev-w25-rseq.cmd.txt";
    const LANE_DOC: &str = "docs/tracku/W25_RSEQ.md";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";
    const LOG: &str = "kernel/logs/w25-rseq/carrier-release.host-smp1-m768.log";
    const LOG_CMD: &str = "kernel/logs/w25-rseq/carrier-release.host-smp1-m768.cmd.txt";
    const INIT_C: &str = "tools/linux-guest/src/w25-rseq-init.c";
    const UART_H: &str = "tools/linux-guest/src/w25-rseq-uart.h";
    const PROBE_LOG: &str = "kernel/logs/w25-rseq/host-probe.log";
    const DIFF: &str = "kernel/logs/corr-w25-rseq/suite-failed-diff.txt";
    const BASE_FAILED: &str = "kernel/logs/corr-w25-rseq/base-failed.txt";
    const HEAD_FAILED: &str = "kernel/logs/corr-w25-rseq/head-failed.txt";
    const BASE_SUITE: &str = "kernel/logs/corr-w25-rseq/base-suite.log";
    const HEAD_SUITE: &str = "kernel/logs/corr-w25-rseq/head-suite.log";
    const MARK: &str = "corr-w25-rseq";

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

    /// The lane's own window is pinned literally (the
    /// head-relative class): `git merge-base HEAD
    /// origin/wave1/integration` resolves to HEAD itself
    /// once this corr branch is merged, which would empty
    /// every `base..HEAD` delta these guards re-derive.
    /// Base = the integration tip this lane branched off
    /// (`39d200e79` -- the tip carrying the review merge
    /// `cc060b11e` plus the integrator census heal); head =
    /// this lane's last content commit `LANE_HEAD`. The
    /// commits above `LANE_HEAD` touch only this pin file
    /// (window literals + guard refinement), the evidence
    /// logs, and the corr sidecar's gate-tails patch, so
    /// the window still covers every authored byte outside
    /// them.
    const LANE_HEAD: &str = "7b37a6e1862ff8de24a8b48a8f4a63438a0ad265";
    fn merge_base() -> String {
        "39d200e79cd902a3ef71305c597524090f264452".to_string()
    }

    /// `git diff --name-only <base>..<LANE_HEAD> -- <paths...>`.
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

    // === F-W25RQ-REV-1 (nn): the len!=32 alignment floor --
    //        every record surface names the upstream
    //        `__alignof__(*rseq)`=8 floor (+ len>=28) and
    //        attributes the stricter 32-align to the Ubuntu
    //        host tree only.

    /// The wire premise re-read on the committed carrier --
    /// `w25rq frk inh=0 un=0 g64=0 pk=-16 ok=1`: the child's
    /// len-64 flexible-len register is the wire proof that
    /// len!=32 registers (honest verdict, only the recorded
    /// mechanism was overstated); the host probe's own
    /// `reg64=0` is the same door on the host kernel. The
    /// healed surfaces name `__alignof__(*rseq)`=8 on init.c
    /// + uart.h (the defect pin's required surfaces) and
    /// drop both falsified literals from init.c + uart.h +
    /// host-probe.log, whose header now attributes the
    /// stricter 32-align-for-len!=32 gate to THIS Ubuntu
    /// host tree (independent probe len64 +8/+16/+24 all
    /// -EINVAL there).
    #[test]
    fn corr_rev1_align_floor_named() {
        // Premise: the committed wire carries the honest
        // len-64 register verdicts.
        let log = read_anchor(LOG);
        assert!(
            log.contains("w25rq frk inh=0 un=0 g64=0 pk=-16 ok=1"),
            "F-1 premise gone: carrier frk fields moved"
        );
        let probe = read_anchor(PROBE_LOG);
        assert!(
            probe.contains("reg64=0"),
            "F-1 premise gone: host probe len-64 register missing"
        );
        // Healed: the true align floor named on both required
        // surfaces.
        for (name, path) in [("init.c", INIT_C), ("uart.h", UART_H)] {
            let text = read_anchor(path);
            assert!(
                text.contains("__alignof__(*rseq)"),
                "F-W25RQ-REV-1 unhealed: {name} does not name __alignof__(*rseq)=8"
            );
        }
        // Healed: every falsified literal gone from every
        // surface the defect pin scans.
        for (name, path) in [
            ("init.c", INIT_C),
            ("uart.h", UART_H),
            ("host-probe.log", PROBE_LOG),
        ] {
            let text = read_anchor(path);
            for falsified in ["len!=32 needs 32-align", "len!=32 needs 32-byte alignment"] {
                assert!(
                    !text.contains(falsified),
                    "F-W25RQ-REV-1 unhealed: {name} still records {falsified}"
                );
            }
        }
        // Healed detail: the corrected mechanism reads
        // "only __alignof__(*rseq)=8 alignment" and
        // attributes the stricter gate to the Ubuntu host
        // tree on init.c + the probe log header.
        let init = read_anchor(INIT_C);
        for needle in [
            "needs only __alignof__(*rseq)=8 alignment",
            "the Ubuntu host tree probes stricter",
        ] {
            assert!(
                init.contains(needle),
                "F-W25RQ-REV-1 unhealed: init.c missing the corrected mechanism {needle:?}"
            );
        }
        for needle in [
            "needs only __alignof__(*rseq)=8 alignment",
            "THIS host tree",
        ] {
            assert!(
                probe.contains(needle),
                "F-W25RQ-REV-1 unhealed: host-probe.log missing the corrected mechanism {needle:?}"
            );
        }
        // The honest 32-align necessity for len==32 still
        // stands (the gate was never falsified for the
        // exact-size door).
        for (name, path) in [
            ("init.c", INIT_C),
            ("uart.h", UART_H),
            ("host-probe.log", PROBE_LOG),
        ] {
            let text = read_anchor(path);
            assert!(
                text.contains("len==32 needs 32-align"),
                "F-1 over-reverted: {name} lost the honest len==32 align gate"
            );
        }
    }

    // === F-W25RQ-REV-2 (nn): the CONFIG_RSEQ door -- init.c
    //        records the real `config RSEQ bool ... if
    //        EXPERT; default y` form plus the COND_SYSCALL
    //        ENOSYS fallback.

    /// The wire premise re-read -- `w25rq reg rc=0 ok=1` is
    /// the door-enabled proof for THIS build, which is all
    /// the evidence ever needed. The healed init.c comment
    /// names the real config form (`bool ... if EXPERT,
    /// default y` under HAVE_RSEQ) and the COND_SYSCALL
    /// -ENOSYS fallback, and drops both falsified literals
    /// ("def_bool", "no config byte that can absent the
    /// door").
    #[test]
    fn corr_rev2_config_door_recorded() {
        // Premise: the wire's reg door is the enabled-build
        // proof.
        let log = read_anchor(LOG);
        assert!(
            log.contains("w25rq reg rc=0 ok=1"),
            "F-2 premise gone: carrier reg fields moved"
        );
        let init = read_anchor(INIT_C);
        // Healed: the real config form + fallback named.
        for needle in [
            "config RSEQ bool",
            "if EXPERT",
            "default y",
            "COND_SYSCALL(rseq)",
        ] {
            assert!(
                init.contains(needle),
                "F-W25RQ-REV-2 unhealed: init.c missing the real config form {needle:?}"
            );
        }
        // Healed: both falsified literals gone.
        for falsified in ["def_bool", "no config byte that can absent the door"] {
            assert!(
                !init.contains(falsified),
                "F-W25RQ-REV-2 unhealed: init.c still records {falsified}"
            );
        }
        // The honest claim stands: the wire's rc=0 proves
        // the door enabled in THIS build.
        assert!(
            init.contains("proves it enabled in THIS build"),
            "F-2 over-reverted: init.c lost the build-scoped proof wording"
        );
    }

    // === F-W25RQ-REV-3 (nn): the unregister sig check's
    //        EPERM -- every record surface cites the rseq(2)
    //        man page's verbatim EPERM entry for this door;
    //        the understatement nuance re-scopes to the
    //        already-registered wrong-sig re-register door
    //        it actually belongs to.

    /// The wire premise re-read -- `w25rq usg rc=-1 ok=1`:
    /// the wrong-sig unregister answers -EPERM exactly as
    /// the man page's ERRORS section documents ("EPERM --
    /// The sig argument does not match the sig received on
    /// registration"). The healed surfaces (lane doc +
    /// init.c stage gloss + init.c door comment + impl pin
    /// `//` comment) all drop the falsified understatement
    /// /groups-it-under-EINVAL phrasing; init.c's door
    /// comment now attaches the undocumented-EPERM nuance
    /// to the already-registered wrong-sig re-register
    /// door, where it is true (the review's host probe
    /// measured epr=-1 there).
    #[test]
    fn corr_rev3_man_page_eperm_cited() {
        // Premise: the committed wire carries the honest
        // usg verdict.
        let log = read_anchor(LOG);
        assert!(
            log.contains("w25rq usg rc=-1 ok=1"),
            "F-3 premise gone: carrier usg fields moved"
        );
        // Healed: every falsified literal gone from every
        // surface the defect pin scans.
        for (name, path) in [
            ("lane doc", LANE_DOC),
            ("init.c", INIT_C),
            ("impl pin", IMPL_PIN),
        ] {
            let text = read_anchor(path);
            for falsified in [
                "the man page understates",
                "one man page",
                "the man page groups it under",
                "the man page's EINVAL",
            ] {
                assert!(
                    !text.contains(falsified),
                    "F-W25RQ-REV-3 unhealed: {name} still records {falsified}"
                );
            }
        }
        // Healed detail: the corrected surfaces cite the
        // man page's documented EPERM entry for this door.
        let doc = read_anchor(LANE_DOC);
        assert!(
            doc.contains("the rseq(2) man page documents verbatim"),
            "F-W25RQ-REV-3 unhealed: doc does not cite the man page's EPERM entry"
        );
        let init = read_anchor(INIT_C);
        for needle in [
            "page documents EPERM verbatim for this door",
            "the rseq(2) man page lists verbatim for this door",
            "already-registered wrong-sig re-register door",
        ] {
            assert!(
                init.contains(needle),
                "F-W25RQ-REV-3 unhealed: init.c missing the corrected citation {needle:?}"
            );
        }
        let pin = read_anchor(IMPL_PIN);
        assert!(
            pin.contains("the rseq(2) man page lists it"),
            "F-W25RQ-REV-3 unhealed: impl pin does not cite the man page's EPERM entry"
        );
    }

    // === F-W25RQ-REV-4 (nn): getcpu's third arg -- both
    //        surfaces name it `unused`; the kernel ignores
    //        it outright.

    /// The wire premise re-read -- `w25rq cpu st=0 cp=0
    /// nid=0 cid=0 gc=0 ok=1`: the getcpu contrast stands
    /// verbatim (the persona passes NULL either way, so no
    /// measured verdict moves). The healed surfaces name
    /// arg3 `unused` / ignored and drop both must-be-NULL
    /// literals; uart.h carries the review's probe detail
    /// (a garbage arg still returns 0).
    #[test]
    fn corr_rev4_getcpu_arg3_unused() {
        // Premise: the committed wire carries the honest
        // cpu contrast.
        let log = read_anchor(LOG);
        assert!(
            log.contains("w25rq cpu st=0 cp=0 nid=0 cid=0 gc=0 ok=1"),
            "F-4 premise gone: carrier cpu fields moved"
        );
        // Healed: both must-be-NULL literals gone from the
        // surfaces the defect pin scans.
        for (name, path) in [("uart.h", UART_H), ("init.c", INIT_C)] {
            let text = read_anchor(path);
            for falsified in ["tcache arg must be NULL", "tcache must be"] {
                assert!(
                    !text.contains(falsified),
                    "F-W25RQ-REV-4 unhealed: {name} still records {falsified}"
                );
            }
        }
        // Healed detail: arg3 named `unused`/ignored on
        // both surfaces.
        let uart = read_anchor(UART_H);
        for needle in ["`unused`", "ignores it outright"] {
            assert!(
                uart.contains(needle),
                "F-W25RQ-REV-4 unhealed: uart.h missing {needle:?}"
            );
        }
        let init = read_anchor(INIT_C);
        for needle in ["`unused`", "ignores it outright"] {
            assert!(
                init.contains(needle),
                "F-W25RQ-REV-4 unhealed: init.c missing {needle:?}"
            );
        }
    }

    // === The defect pins stand verbatim; the review doc's
    //        findings stand verbatim and the append-only
    //        corrective addendum closes all four.

    /// Every `defect_n_w25rq_rev*` pin exists verbatim in the
    /// frozen review pin file (zero diff over the merge
    /// base), every finding id is verbatim in the review doc
    /// (append-only delta), and the addendum marks all four
    /// CLOSED.
    #[test]
    fn corr_defect_pins_verbatim() {
        let rev = read_anchor(REV_PIN);
        for pin in [
            "defect_n_w25rq_rev1_len_neq32_32align",
            "defect_n_w25rq_rev2_config_rseq_door",
            "defect_n_w25rq_rev3_man_page_eperm",
            "defect_n_w25rq_rev4_getcpu_tcache_null",
        ] {
            assert!(rev.contains(pin), "defect pin missing: {pin}");
        }
        let base = merge_base();
        assert!(
            diff_names(&base, &[REV_PIN]).is_empty(),
            "frozen review pin edited"
        );
        let doc = read_anchor(REVIEW_DOC);
        for id in [
            "F-W25RQ-REV-1",
            "F-W25RQ-REV-2",
            "F-W25RQ-REV-3",
            "F-W25RQ-REV-4",
        ] {
            assert!(doc.contains(id), "finding id missing: {id}");
        }
        // The review doc delta is append-only -- the findings
        // stand verbatim.
        for l in diff_text(&base, REVIEW_DOC).lines() {
            if l.starts_with('-') && !l.starts_with("---") {
                panic!("review doc append-only violated, deleted line {l:?}");
            }
        }
        let addendum = doc
            .split("## Corrective addendum (corr-w25-rseq)")
            .nth(1)
            .expect("corrective addendum missing");
        for id in [
            "F-W25RQ-REV-1",
            "F-W25RQ-REV-2",
            "F-W25RQ-REV-3",
            "F-W25RQ-REV-4",
        ] {
            assert!(addendum.contains(id), "addendum missing {id}");
        }
        assert_eq!(
            addendum.matches("| CLOSED |").count(),
            4,
            "the addendum must close all four findings"
        );
        let corr = read_anchor(CORR_DOC);
        for id in [
            "F-W25RQ-REV-1",
            "F-W25RQ-REV-2",
            "F-W25RQ-REV-3",
            "F-W25RQ-REV-4",
        ] {
            assert!(corr.contains(id), "corr doc missing {id}");
        }
        assert!(corr.contains(MARK), "corr doc unmarked");
    }

    // === Scope guard: the declared fix surfaces plus the
    //        record surfaces -- zero kernel/src, shared,
    //        libveridian, vmm_smoke, pm, init bytes; the
    //        tools delta is init.c + uart.h `/* */` comment
    //        lines only; the impl-pin delta is `//` comment
    //        lines only; the host-probe.log delta is `#`
    //        header lines only; the frozen pins + carrier +
    //        rev evidence untouched; the review doc
    //        append-only; removed lines confined to the
    //        falsified literals; the TRACKER delta the new
    //        END row only; lib.rs + .gitignore add-only.

    /// The lane delta over the merge-base window touches no
    /// `kernel/src`, `shared`, `libveridian`, `vmm_smoke`,
    /// `pm`, or `init` bytes; the `tools` delta is init.c +
    /// uart.h alone and every changed line sits inside a
    /// `/* */` comment; the impl pin's changed lines are all
    /// `//` comment text; the host-probe.log delta is `#`
    /// header lines only; the frozen review pin, carrier
    /// pair, rev sidecar, `kernel/logs/rev-w25-rseq/`, and
    /// every other `kernel/logs/w25-rseq/` file are
    /// byte-identical; the review doc delta is append-only;
    /// the doc/init.c/uart.h/impl-pin/probe-log removed
    /// lines are bounded to the fix sites and their joined
    /// text carries the falsified literals; the TRACKER
    /// delta is the new `| corr-w25-rseq |` END row only;
    /// the lib.rs + .gitignore deltas are add-only;
    /// everything else sits on declared record surfaces.
    #[test]
    fn corr_scope_declared_surfaces() {
        let base = merge_base();
        for dir in [
            "kernel/src",
            "shared",
            "libveridian",
            "vmm_smoke",
            "pm",
            "init",
        ] {
            let names = diff_names(&base, &[dir]);
            assert!(
                names.is_empty(),
                "corr lane authored {dir} bytes: {names:?}"
            );
        }
        // The tools delta is init.c + uart.h alone, comment
        // lines inside `/* */` blocks only.
        let mut tool_names = diff_names(&base, &["tools"]);
        tool_names.sort();
        let mut want = vec![INIT_C.to_string(), UART_H.to_string()];
        want.sort();
        assert_eq!(
            tool_names, want,
            "tools delta touched files beyond init.c + uart.h: {tool_names:?}"
        );
        for path in [INIT_C, UART_H] {
            for l in diff_text(&base, path).lines() {
                let body = match l.strip_prefix('+').or_else(|| l.strip_prefix('-')) {
                    Some(b) if !l.starts_with("+++") && !l.starts_with("---") => b,
                    _ => continue,
                };
                let t = body.trim_start();
                assert!(
                    t.starts_with('*') || t.starts_with("/*") || t.starts_with("*/"),
                    "{path} delta touched a non-comment line: {body:?}"
                );
            }
        }
        // The impl-pin delta is confined to `//` comment
        // lines.
        for l in diff_text(&base, IMPL_PIN).lines() {
            let body = match l.strip_prefix('+').or_else(|| l.strip_prefix('-')) {
                Some(b) if !l.starts_with("+++") && !l.starts_with("---") => b,
                _ => continue,
            };
            assert!(
                body.trim_start().starts_with("//"),
                "impl pin delta touched a non-comment line: {body:?}"
            );
        }
        // The host-probe.log delta is confined to `#`
        // comment lines.
        for l in diff_text(&base, PROBE_LOG).lines() {
            let body = match l.strip_prefix('+').or_else(|| l.strip_prefix('-')) {
                Some(b) if !l.starts_with("+++") && !l.starts_with("---") => b,
                _ => continue,
            };
            assert!(
                body.trim_start().starts_with('#'),
                "host-probe.log delta touched a non-comment line: {body:?}"
            );
        }
        // Frozen + evidence surfaces byte-identical
        // (kernel/logs/w25-rseq/ except the host-probe.log
        // fix site; kernel/logs/rev-w25-rseq/ wholesale).
        for p in [
            REV_PIN,
            LOG,
            LOG_CMD,
            LANE_SIDECAR,
            REV_SIDECAR,
            "kernel/logs/rev-w25-rseq",
        ] {
            assert!(
                diff_names(&base, &[p]).is_empty(),
                "frozen/evidence surface edited: {p}"
            );
        }
        assert_eq!(
            diff_names(&base, &["kernel/logs/w25-rseq"]),
            vec![PROBE_LOG.to_string()],
            "kernel/logs/w25-rseq delta touched files beyond host-probe.log"
        );
        // The review doc's delta is append-only -- the
        // findings stand verbatim.
        for l in diff_text(&base, REVIEW_DOC).lines() {
            if l.starts_with('-') && !l.starts_with("---") {
                panic!("review doc append-only violated, deleted line {l:?}");
            }
        }
        // Bounded removed sets whose joined text carries the
        // falsified literals (space-joined: the literals
        // wrap across the removed lines' breaks).
        for (path, bound, needles) in [
            (LANE_DOC, 4usize, vec!["the man page understates"]),
            (
                INIT_C,
                14usize,
                vec![
                    "len!=32 needs 32-align",
                    "def_bool",
                    "no config byte that can",
                    "one man page",
                    "the man page groups it under",
                    "tcache arg must be NULL",
                ],
            ),
            (UART_H, 4usize, vec!["tcache must be"]),
            (PROBE_LOG, 4usize, vec!["len!=32 needs 32-align"]),
            (IMPL_PIN, 4usize, vec!["the man page's EINVAL"]),
        ] {
            let diff = diff_text(&base, path);
            let mut removed: Vec<&str> = Vec::new();
            for l in diff.lines() {
                if l.starts_with('-') && !l.starts_with("---") {
                    removed.push(&l[1..]);
                }
            }
            assert!(
                removed.len() <= bound,
                "{path} delta removed {} lines -- beyond the fix sites",
                removed.len()
            );
            let joined = removed.join(" ");
            for needle in needles {
                assert!(
                    joined.contains(needle),
                    "{path} delta does not remove the falsified {needle}"
                );
            }
        }
        // The TRACKER delta is confined to this lane's new
        // END row (neither the impl row nor the rev row's
        // verbatim finding quotes needed an edit -- no
        // defect pin scans the ledger for these literals).
        for l in diff_text(&base, TRACKER).lines() {
            let body = match l.strip_prefix('+').or_else(|| l.strip_prefix('-')) {
                Some(b) if !l.starts_with("+++") && !l.starts_with("---") => b,
                _ => continue,
            };
            if body.trim().is_empty() {
                continue;
            }
            assert!(
                body.starts_with("| corr-w25-rseq |"),
                "TRACKER delta touched another row: {body:?}"
            );
        }
        // .gitignore + lib.rs add-only.
        for path in [GITIGNORE, LIB_RS] {
            for l in diff_text(&base, path).lines() {
                if l.starts_with('-') && !l.starts_with("---") {
                    panic!("{path} delta removed a line: {l:?}");
                }
            }
        }
        for l in diff_text(&base, LIB_RS).lines() {
            let body = match l.strip_prefix('+') {
                Some(b) if !l.starts_with("+++") => b,
                _ => continue,
            };
            if body.trim().is_empty() {
                continue;
            }
            let t = body.trim_start();
            assert!(
                t.contains("corr_w25_rseq")
                    || t.contains("corr-w25-rseq")
                    || t.starts_with("//")
                    || t.starts_with("/*")
                    || t.starts_with("pub mod "),
                "lib.rs delta added an unrelated line: {body:?}"
            );
        }
        let declared = [
            ".gitignore",
            TRACKER,
            CORR_DOC,
            REVIEW_DOC,
            SIDECAR,
            LANE_DOC,
            LIB_RS,
            SELF_RS,
            IMPL_PIN,
            INIT_C,
            UART_H,
            PROBE_LOG,
        ];
        for f in diff_names(&base, &["."]) {
            assert!(
                declared.contains(&f.as_str()) || f.starts_with("kernel/logs/corr-w25-rseq/"),
                "undeclared file in the lane delta: {f}"
            );
        }
    }

    // === Lane bookkeeping

    /// The corr lane's own bookkeeping: TRACK-U END row,
    /// lib.rs sorted MODS + pair-adjacent ROWS + END decl,
    /// corr doc + sidecar exist, gate evidence files exist,
    /// US-ASCII authored surfaces, the review addendum
    /// marked, and the `.gitignore` negations for the lane's
    /// gate logs.
    #[test]
    fn corr_bookkeeping() {
        let ledger = read_anchor(TRACKER);
        let last_row = ledger
            .lines()
            .rfind(|l| l.starts_with("| "))
            .expect("a ledger row");
        assert!(
            last_row.starts_with("| corr-w25-rseq |") || successor_admits(last_row),
            "the END row admits this lane"
        );
        let corr_row = tracker_row(&ledger, "corr-w25-rseq");
        assert!(!corr_row.is_empty(), "TRACK-U corr row missing");
        assert!(corr_row.is_ascii(), "the corr ledger row is non-ASCII");
        let lib = read_anchor(LIB_RS);
        let last_mod = lib
            .lines()
            .rfind(|l| l.trim_start().starts_with("pub mod "))
            .expect("a pub mod decl")
            .trim();
        assert!(
            last_mod == "pub mod r_corr_w25_rseq;" || successor_admits(last_mod),
            "the END decl block carries this pin"
        );
        assert!(lib.contains("pub mod r_corr_w25_rseq;"), "corr decl absent");
        assert!(lib.contains("\"r_corr_w25_rseq\""), "MODS admit");
        assert!(lib.contains("\"| corr-w25-rseq |\""), "ROWS admit");
        // Sorted MODS seat: r_corr_w25_rlimit_rusage <
        // r_corr_w25_rseq < r_corr_w25_rtc_wallclock.
        let mine = line_idx(&lib, "\"r_corr_w25_rseq\"");
        let prev = line_idx(&lib, "\"r_corr_w25_rlimit_rusage\"");
        let next = line_idx(&lib, "\"r_corr_w25_rtc_wallclock\"");
        assert!(prev < mine && mine < next, "MODS insert not sorted");
        // Pair-adjacent ROWS: directly after
        // | w25-rseq-rev |.
        let rev_row = line_idx(&lib, "\"| w25-rseq-rev |\"");
        let my_row = line_idx(&lib, "\"| corr-w25-rseq |\"");
        assert_eq!(
            my_row,
            rev_row + 1,
            "corr row not pair-adjacent to the review row"
        );
        assert!(anchor_path(CORR_DOC).exists(), "corr doc absent");
        assert!(anchor_path(SIDECAR).exists(), "corr sidecar absent");
        let corr = read_anchor(CORR_DOC);
        for id in [
            "F-W25RQ-REV-1",
            "F-W25RQ-REV-2",
            "F-W25RQ-REV-3",
            "F-W25RQ-REV-4",
        ] {
            assert!(corr.contains(id), "corr doc missing {id}");
        }
        // Whole-file ASCII on every surface this lane
        // authored or appended to.
        for path in [
            SELF_RS, CORR_DOC, REVIEW_DOC, SIDECAR, LANE_DOC, IMPL_PIN, INIT_C, UART_H, PROBE_LOG,
        ] {
            assert_ascii(path);
        }
        // TRACKER/LIB carry pre-existing non-ASCII bytes --
        // line-level ASCII on the lines this lane added.
        let base = merge_base();
        for path in [LIB_RS, TRACKER] {
            for l in diff_text(&base, path).lines() {
                if let Some(b) = l.strip_prefix('+') {
                    if !l.starts_with("+++") {
                        assert!(b.is_ascii(), "non-ASCII added line in {path}");
                    }
                }
            }
        }
        let rev = read_anchor(REVIEW_DOC);
        assert!(rev.contains(MARK), "review addendum unmarked");
        // The paired-suite gate logs land under
        // kernel/logs/corr-w25-rseq/ -- the .gitignore
        // negations keep them committable.
        for p in [DIFF, BASE_FAILED, HEAD_FAILED, BASE_SUITE, HEAD_SUITE] {
            assert!(anchor_path(p).exists(), "gate evidence missing: {p}");
        }
        let gi = read_anchor(GITIGNORE);
        for needle in [
            "!kernel/logs/corr-w25-rseq/**/*.log",
            "!kernel/logs/corr-w25-rseq/**/*.txt",
        ] {
            assert!(gi.contains(needle), ".gitignore missing {needle}");
        }
    }
}
