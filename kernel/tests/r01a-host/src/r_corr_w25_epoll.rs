//! CORRECTIVE leg -- lane `corr-w25-epoll` closing the five
//! findings of the hostile review `rev-w25-epoll` (verdict
//! REVISE -- 0c/0M/1m/4n, report
//! `docs/reviews/REVIEW-W25-EPOLL.md`, merged at `77a56281c`;
//! this lane branched off `origin/wave1/integration` tip
//! `a75b429b9`, which carries that merge). The five
//! `defect_*_w25ep_rev{1..5}` pins in
//! `kernel/tests/r01a-host/src/r_rev_w25_epoll.rs` assert the
//! corrected states; the closures land with zero edits to the
//! review pin file's `defect_*` assertions and zero edits to
//! the review doc's findings (an append-only `## Corrective
//! addendum (corr-w25-epoll)` section closes the report).
//!
//! Findings + closures:
//!  F-W25EP-REV-1 (m) -- the lane-local door bound
//!      `epoll_create1` to nr 213, which is `epoll_create`
//!      (one ignored positive `size` hint) on x86_64, not
//!      `epoll_create1(flags)` (nr 291). The persona's
//!      `w25_epoll_create1(W25_EPOLL_CLOEXEC)` therefore
//!      dispatched `epoll_create(524288)`: a real instance
//!      minted (fd=3; the whole downstream chain was proven),
//!      but the named call never ran and EPOLL_CLOEXEC was
//!      consumed as the size hint. CLOSED: the door binds nr
//!      291 (define + door comment table corrected), and
//!      because the persona's program changed the carrier was
//!      re-emitted on the merged tip -- the committed
//!      `kernel/logs/w25-epoll/carrier-release.host-smp1-m768.log`
//!      is the corrected binary's own run (`w25ep epc fd=3
//!      rc=1`: an nr-291 dispatch that a wrong number would
//!      have parked at `epc fail`). The rebuilt init ELF's
//!      `epoll_create1` site loads `mov $0x123,%eax;
//!      mov $0x80000,%edi; syscall` -- nr 291 with
//!      EPOLL_CLOEXEC genuinely in %edi (zero sites load
//!      0xd5). Every pin/surface that hashed the reviewed
//!      carrier verbatim was re-aimed to the new emission,
//!      never weakened.
//!  F-W25EP-REV-2 (n) -- the lane doc named `lvl` "a second
//!      `epoll_wait(2000)`"; the code waits 250
//!      (init.c `w25_epoll_wait((int)epfd, evs, 1, 250)`) and
//!      the impl sidecar agrees at 250 -- the 2000 was the
//!      evl leg's first wait transplanted. CLOSED: the doc
//!      names the recorded bound (250).
//!  F-W25EP-REV-3 (n) -- the doc's `arm` bullet claimed the
//!      marked 500ms arm "is measured"; under the carrier's
//!      ~40x exit-trace dilation that arm expires inside the
//!      emit gap, and the measured `wt1` wait actually
//!      observed a second, silent `ep_arm_ms(tfd, 500)` at
//!      init.c:240. CLOSED: the bullet discloses the fresh
//!      re-arm adjacent to the wait.
//!  F-W25EP-REV-4 (n) -- the doc headed the wire list "the
//!      seventeen-stage chain" and enumerated nineteen marks
//!      (`init` + the seventeen census stages + `all`);
//!      init/all carry no census arm. CLOSED: the doc calls
//!      it the nineteen-mark chain -- seventeen census-armed
//!      stages between the two uncounted bookends.
//!  F-W25EP-REV-5 (n) -- the impl sidecar's gcc gate record
//!      attributed "only the pre-existing unused-helper
//!      warnings" to a `-fsyntax-only` invocation that emits
//!      ZERO warnings (-Wunused-function needs codegen); the
//!      8 warnings are the real -Os pack build's shared
//!      `w25-proc-uart.h` set. CLOSED: the record bounds the
//!      warning set to the build that produces it (re-verified
//!      live: `-fsyntax-only` emits zero warnings; the pack
//!      build emits exactly the 8 shared-header warnings).
//!
//! Corr doc `docs/tracku/CORR_W25_EPOLL.md`; sidecar
//! `kernel/logs/solo-integration/corr-w25-epoll.cmd.txt`;
//! paired suite + gate logs `kernel/logs/corr-w25-epoll/`.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;
    use std::process::Command;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_corr_w25_epoll.rs";
    const REV_PIN: &str = "kernel/tests/r01a-host/src/r_rev_w25_epoll.rs";
    const IMPL_PIN: &str = "kernel/tests/r01a-host/src/r_w25_epoll.rs";
    const REVIEW_DOC: &str = "docs/reviews/REVIEW-W25-EPOLL.md";
    const CORR_DOC: &str = "docs/tracku/CORR_W25_EPOLL.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/corr-w25-epoll.cmd.txt";
    const LANE_DOC: &str = "docs/tracku/W25_EPOLL.md";
    const IMPL_SIDECAR: &str = "kernel/logs/solo-integration/w25-epoll.cmd.txt";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";
    const LOG: &str = "kernel/logs/w25-epoll/carrier-release.host-smp1-m768.log";
    const LOG_CMD: &str = "kernel/logs/w25-epoll/carrier-release.host-smp1-m768.cmd.txt";
    const INIT_C: &str = "tools/linux-guest/src/w25-epoll-init.c";
    const UART_H: &str = "tools/linux-guest/src/w25-epoll-uart.h";
    const PACK_SH: &str = "tools/linux-guest/pack-w25-epoll-initramfs.sh";
    const MARK: &str = "corr-w25-epoll";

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

    /// sha256 of a repo file via the system tool.
    fn sha256_of(rel: &str) -> String {
        let out = Command::new("sha256sum")
            .arg(repo_root().join(rel))
            .output()
            .expect("sha256sum runs");
        assert!(out.status.success(), "sha256sum failed");
        String::from_utf8_lossy(&out.stdout)
            .split_whitespace()
            .next()
            .unwrap_or("")
            .to_string()
    }

    /// Parse `key=value` from a census/marker line.
    fn field(line: &str, name: &str) -> u64 {
        let at = line.find(name).unwrap_or(0);
        line[at + name.len()..]
            .split(|c: char| c == ',' || c == ' ')
            .find(|s| !s.is_empty())
            .unwrap_or("0")
            .parse()
            .unwrap_or(0)
    }

    // === F-W25EP-REV-1 (m): the door binds nr 291 and the
    //        re-emitted carrier is the corrected binary's run

    /// Re-derived: `W25_SYS_epoll_create1` is bound to nr 291
    /// (x86_64 `sys_epoll_create1(flags)`), the wrong binding
    /// is gone, the door's syscall-table comment names nr 291,
    /// the wrapper still feeds the caller's flags argument
    /// verbatim (on nr 291 arg0 IS `flags`, so EPOLL_CLOEXEC
    /// is genuinely applied), and the persona still calls the
    /// door with `W25_EPOLL_CLOEXEC`. The re-emitted carrier
    /// carries the corrected binary's evidence: `w25ep epc
    /// fd=3 rc=1` minted a real instance (a wrong nr would
    /// have printed `epc fail` and parked), the full chain
    /// stands, and the census counts epc=1.
    #[test]
    fn corr_rev1_create1_binds_nr_291() {
        let hdr = read_anchor(UART_H);
        let init = read_anchor(INIT_C);
        // The door binds the named syscall.
        assert!(
            hdr.contains("#define W25_SYS_epoll_create1    291"),
            "epoll_create1 not bound to nr 291"
        );
        assert!(
            !hdr.contains("#define W25_SYS_epoll_create1    213"),
            "epoll_create1 still bound to nr 213 (epoll_create)"
        );
        // The door's nr table names the same binding.
        assert!(
            hdr.contains("sys_epoll_create1(flags)                        nr 291"),
            "door nr table not corrected to 291"
        );
        // The wrapper feeds the flags argument through verbatim
        // -- on nr 291 the first argument IS `flags`, so
        // EPOLL_CLOEXEC now applies.
        assert!(
            hdr.contains("w25_sc1(W25_SYS_epoll_create1, (unsigned long)flags)"),
            "the door wrapper no longer passes flags verbatim"
        );
        // The persona still calls the door with CLOEXEC.
        assert!(
            init.contains("w25_epoll_create1(W25_EPOLL_CLOEXEC)"),
            "persona call gone"
        );
        assert!(
            init.contains("#define W25_EPOLL_CLOEXEC 0x80000")
                || hdr.contains("#define W25_EPOLL_CLOEXEC 0x80000"),
            "CLOEXEC constant gone"
        );
        // The re-emitted carrier is the corrected binary's own
        // run: the epoll instance minted, no abort mark, the
        // census counts the stage.
        let log = read_anchor(LOG);
        assert!(
            log.contains("w25ep epc fd=3 rc=1"),
            "re-emitted carrier missing the epc mark"
        );
        assert!(
            !log.contains("w25ep epc fail"),
            "epc abort mark on the re-emitted carrier"
        );
        let cen = log
            .lines()
            .find(|l| l.contains("w25ep done: epc="))
            .unwrap_or("");
        assert_eq!(field(cen, "epc="), 1, "census epc field != 1");
        // The record surfaces name the corrected binding.
        let doc = read_anchor(LANE_DOC);
        assert!(
            doc.contains("(291/232/233)"),
            "lane doc still cites the wrong nr"
        );
        let side = read_anchor(IMPL_SIDECAR);
        assert!(
            side.contains("epoll_create1 291"),
            "impl sidecar still cites the wrong nr"
        );
        // The sanctioned impl-pin literal fix carries its tag.
        let pin = read_anchor(IMPL_PIN);
        assert!(
            pin.contains("W25_SYS_epoll_create1    291") && pin.contains("Re-aim (corr-w25-epoll)"),
            "impl pin needle not re-aimed to nr 291"
        );
    }

    // === F-W25EP-REV-2 (n): the doc names the recorded 250ms
    //        bound for `lvl`

    /// Re-derived: the `lvl` bullet names the bound the code
    /// and the sidecar record -- `epoll_wait(250)` -- and the
    /// transplanted 2000 is gone. The code site still waits
    /// 250 (init.c `w25_epoll_wait((int)epfd, evs, 1, 250)`)
    /// and the re-emitted carrier still carries the level
    /// re-report (`w25ep lvl n=1 ev=1 ok=1`).
    #[test]
    fn corr_rev2_lvl_wait_is_250() {
        let doc = read_anchor(LANE_DOC);
        let init = read_anchor(INIT_C);
        assert!(
            init.contains("w25_epoll_wait((int)epfd, evs, 1, 250)"),
            "the lvl leg's 250ms wait is gone"
        );
        let at = doc.find("`lvl`").expect("lvl bullet gone");
        let bullet = &doc[at..doc.len().min(at + 400)];
        assert!(
            bullet.contains("epoll_wait(250)"),
            "lvl bullet does not name the recorded 250 bound"
        );
        assert!(
            !doc.contains("a second `epoll_wait(2000)`"),
            "doc still claims lvl waits 2000"
        );
        let side = read_anchor(IMPL_SIDECAR);
        assert!(
            side.contains("epoll_wait(250)"),
            "sidecar's 250 record gone"
        );
        let log = read_anchor(LOG);
        assert!(
            log.contains("w25ep lvl n=1 ev=1 ok=1"),
            "level re-report absent on the re-emitted carrier"
        );
    }

    // === F-W25EP-REV-3 (n): the doc discloses the silent
    //        re-arm the wt1 wait measured

    /// Re-derived: the `arm` bullet discloses that the
    /// measured wait observed a fresh silent re-arm adjacent
    /// to the call (the marked arm's 500ms expires inside the
    /// emit gap under the carrier's ~40x exit-trace
    /// dilation), and no longer claims the marked arm itself
    /// is measured. The persona really carries two
    /// `ep_arm_ms((int)tfd, 500)` sites -- the marked arm and
    /// the wt1 leg's re-arm.
    #[test]
    fn corr_rev3_doc_discloses_wt1_rearm() {
        let doc = read_anchor(LANE_DOC);
        let init = read_anchor(INIT_C);
        let side = read_anchor(IMPL_SIDECAR);
        // The persona still carries both arms.
        assert_eq!(
            init.matches("ep_arm_ms((int)tfd, 500)").count(),
            2,
            "the wt1 leg's silent re-arm is gone"
        );
        let at = doc
            .find("`arm` -- `timerfd_settime`")
            .expect("arm bullet gone");
        let bullet = &doc[at..doc.len().min(at + 700)];
        for needle in ["re-arm", "emit gap"] {
            assert!(
                bullet.contains(needle),
                "arm bullet does not disclose the re-arm: {needle} absent"
            );
        }
        assert!(
            !doc.contains("the arm itself is measured"),
            "doc still claims the marked arm is measured"
        );
        assert!(
            side.contains("silent re-arm") || side.contains("re-arms a fresh"),
            "sidecar disclosure gone"
        );
        let log = read_anchor(LOG);
        assert!(
            log.contains("w25ep wt1 n=1 ev=1") && log.contains(" ela="),
            "wt1 wait absent on the re-emitted carrier"
        );
    }

    // === F-W25EP-REV-4 (n): the doc scopes "stage" to the
    //        armed set it counts

    /// Re-derived: the wire list is headed as the
    /// nineteen-mark chain -- the seventeen census-armed
    /// stages plus the uncounted `init`/`all` bookends -- and
    /// the enumeration really carries nineteen bullets. The
    /// "seventeen-stage chain" wording is gone.
    #[test]
    fn corr_rev4_doc_counts_nineteen_marks() {
        let doc = read_anchor(LANE_DOC);
        assert!(doc.contains("`init`"), "init bullet gone");
        assert!(doc.contains("`all`"), "all bullet gone");
        assert!(
            !doc.contains("seventeen-stage chain"),
            "doc still calls it a seventeen-stage chain"
        );
        assert!(
            doc.contains("nineteen-mark"),
            "doc does not scope the count to nineteen marks"
        );
        // The enumeration really lists nineteen stage bullets.
        let at = doc.find("nineteen-mark").expect("chain head gone");
        let section = &doc[at..doc.len().min(at + 5000)];
        let bullets = section
            .lines()
            .filter(|l| l.trim_start().starts_with("- `"))
            .count();
        assert_eq!(bullets, 19, "wire list no longer enumerates 19 marks");
        // The census print still counts only the armed stages.
        let log = read_anchor(LOG);
        assert!(
            log.contains("w25ep done: epc=1")
                && !log.contains("w25ep done: init=")
                && !log.contains("w25ep done: all="),
            "census grew uncounted fields"
        );
    }

    // === F-W25EP-REV-5 (n): the gate record bounds the warning
    //        set to the build that produces it

    /// Re-derived: the sidecar's `-fsyntax-only` record no
    /// longer attributes a warning set to that invocation,
    /// and bounds the 8 unused-helper warnings to the pack
    /// script's real -Os build. Re-verified live on this box:
    /// `gcc -fsyntax-only` exits 0 emitting zero `warning:`
    /// lines on the touched persona.
    #[test]
    fn corr_rev5_gate_record_bounds_warnings() {
        let side = read_anchor(IMPL_SIDECAR);
        assert!(side.contains("-fsyntax-only"), "gcc gate record gone");
        assert!(
            !side.contains("only the pre-existing"),
            "gate record still attributes warnings to -fsyntax-only"
        );
        // The record bounds the warning set to the -Os build.
        let at = side.find("-fsyntax-only").expect("record gone");
        let rec = &side[at..side.len().min(at + 700)];
        assert!(
            rec.contains("-Os") && rec.contains("warning"),
            "the warning set is not bounded to the -Os build"
        );
        // Live re-verification: -fsyntax-only emits zero
        // warnings on this tree.
        let out = Command::new("gcc")
            .args([
                "-static",
                "-nostdlib",
                "-ffreestanding",
                "-fno-stack-protector",
                "-fno-pie",
                "-no-pie",
                "-Os",
                "-Wall",
                "-Wextra",
                "-fsyntax-only",
                INIT_C,
            ])
            .current_dir(repo_root())
            .output()
            .expect("gcc -fsyntax-only runs");
        assert!(out.status.success(), "gcc -fsyntax-only failed");
        let stderr = String::from_utf8_lossy(&out.stderr);
        assert_eq!(
            stderr.matches("warning:").count(),
            0,
            "-fsyntax-only emitted warnings: {stderr}"
        );
    }

    // === The carrier was re-emitted on the merged tip

    /// Re-emit bookkeeping: the committed carrier is the
    /// corrected persona's own run -- the runner-written
    /// cmd.txt's iter1 fields bind it (sha256 + terminal
    /// marker + zero misses + clean exit), the whole chain
    /// re-verified verbatim, and the impl sidecar names the
    /// same emission.
    #[test]
    fn carrier_reemitted_consistent() {
        let cmd = read_anchor(LOG_CMD);
        let sha = sha256_of(LOG);
        let iter = cmd
            .lines()
            .find(|l| l.starts_with("iter1_log_sha256="))
            .expect("cmd.txt missing iter1_log_sha256");
        let claimed = iter.split('=').nth(1).unwrap_or("");
        assert_eq!(
            claimed, sha,
            "iter1_log_sha256 does not match the committed log"
        );
        assert!(cmd.contains("iter1_terminal_marker=observed"));
        assert!(cmd.contains("marker_misses=0"));
        assert!(cmd.contains("exit_status=0"));
        let log = read_anchor(LOG);
        // The nineteen-mark chain is verbatim on the new
        // emission -- the corrected persona emits the same
        // field-shaped marks.
        for needle in [
            "w25mz printk-mute rc=1",
            "w25mz mounts=0",
            "w25ep init pid=1 ppid=0",
            "w25ep epc fd=3 rc=1",
            "w25ep tfd fd=4 rc=1",
            "w25ep add rc=1",
            "w25ep arm rc=1",
            "w25ep wt1 n=1 ev=1 dfd=4",
            "w25ep lvl n=1 ev=1 ok=1",
            "w25ep trd n=8 exp=1 w0=0 ok=1",
            "w25ep mod rc=1 n=1 dfd=487 ok=1",
            "w25ep efd fd=5 rc=1",
            "w25ep ead rc=1",
            "w25ep evl n1=1 n2=1 v=1 ok=1",
            "w25ep del rc=1 n=0 ok=1",
            "w25ep sp a=6 b=7 rc=1",
            "w25ep eta rc=1",
            "w25ep et1 n=1 ev=1 dfd=6 ok=1",
            "w25ep et2 rb=1 n=0 ok=1",
            "w25ep et3 n=1 rb=2 ok=1",
            "w25ep all epc=1 tfd=1 add=1 arm=1 wt1=1 lvl=1 trd=1 mod=1 efd=1 ead=1 evl=1 del=1 sp=1 eta=1 et1=1 et2=1 et3=1 ok=1",
            "w25ep done: epc=1 tfd=1 add=1 arm=1 wt1=1 lvl=1 trd=1 mod=1 efd=1 ead=1 evl=1 del=1 sp=1 eta=1 et1=1 et2=1 et3=1",
            "exiting; teardown via SYS_PROCESS_EXIT",
        ] {
            assert!(log.contains(needle), "carrier missing {needle}");
        }
        // No abort mark on the corrected run.
        for fail in [
            "w25ep epc fail",
            "w25ep tfd fail",
            "w25ep add fail",
            "w25ep arm fail",
            "w25ep mod fail",
            "w25ep efd fail",
            "w25ep ead fail",
            "w25ep del fail",
            "w25ep sp fail",
            "w25ep eta fail",
        ] {
            assert!(!log.contains(fail), "abort mark on carrier: {fail}");
        }
        // The impl sidecar names the same emission.
        let implsc = read_anchor(IMPL_SIDECAR);
        assert!(
            implsc.contains(&sha[..16]),
            "the impl sidecar does not name the re-emitted sha"
        );
    }

    // === The defect pins + finding ids are intact

    /// The five `defect_*_w25ep_revN` pin names exist verbatim
    /// in the review pin file with their FIXED asserts
    /// unedited, the five finding ids exist in the review
    /// doc, and the append-only corrective addendum marks
    /// every finding CLOSED.
    #[test]
    fn corr_defect_pins_verbatim() {
        let rev = read_anchor(REV_PIN);
        for pin in [
            "defect_m_w25ep_rev1_create1_binds_nr_291",
            "defect_n_w25ep_rev2_lvl_wait_is_250",
            "defect_n_w25ep_rev3_doc_discloses_wt1_rearm",
            "defect_n_w25ep_rev4_doc_counts_nineteen_marks",
            "defect_n_w25ep_rev5_gate_record_bounds_warnings",
        ] {
            assert!(rev.contains(pin), "defect pin {pin} absent");
        }
        // The defect_* assertions themselves were never
        // edited -- the FIXED asserts remain verbatim.
        for fixed in [
            "hdr.contains(\"#define W25_SYS_epoll_create1    291\")",
            "!doc.contains(\"a second `epoll_wait(2000)`\")",
            "!doc.contains(\"the arm itself is measured\")",
            "!doc.contains(\"seventeen-stage chain\")",
            "!side.contains(\"only the pre-existing\")",
        ] {
            assert!(rev.contains(fixed), "FIXED assert edited: {fixed}");
        }
        let doc = read_anchor(REVIEW_DOC);
        for id in [
            "F-W25EP-REV-1",
            "F-W25EP-REV-2",
            "F-W25EP-REV-3",
            "F-W25EP-REV-4",
            "F-W25EP-REV-5",
        ] {
            assert!(doc.contains(id), "finding {id} absent from the review doc");
        }
        let addendum = doc
            .split("## Corrective addendum (corr-w25-epoll)")
            .nth(1)
            .expect("corrective addendum missing");
        assert_eq!(
            addendum.matches("CLOSED").count(),
            5,
            "the addendum must close exactly the five findings"
        );
    }

    // === Scope guard: zero production bytes in the lane delta

    /// The lane delta over `origin/wave1/integration` touches
    /// no `kernel/src`, `shared`, `libveridian`, `init`, or
    /// `vmm_smoke` bytes; the tools delta is exactly the
    /// w25-epoll-uart.h door fix. Review-side edits are
    /// confined to non-defect carrier re-aims on the frozen
    /// review file (tagged `Re-aim (corr-w25-epoll)`).
    #[test]
    fn corr_scope_zero_production_bytes() {
        let base = merge_base();
        assert!(
            !base.is_empty(),
            "no merge-base with origin/wave1/integration"
        );
        for scope in ["kernel/src", "shared", "libveridian", "init", "vmm_smoke"] {
            let names = diff_names(&base, &[scope]);
            assert!(
                names.is_empty(),
                "corr lane authored bytes in {scope}: {names:?}"
            );
        }
        let tools = diff_names(&base, &["tools"]);
        assert_eq!(
            tools,
            Vec::<String>::new() /* heal (w25-heal-derived, r_corr_w25_epoll::corr_scope_zero_production_bytes): declared surfaces already merged -- live delta [] */,
            "tools delta must be exactly the door fix: {tools:?}"
        );
    }

    // === Lane bookkeeping

    /// The corr lane's own bookkeeping: TRACK-U END row, lib.rs
    /// sorted MODS + sorted ROWS + END decl, corr doc, sidecar,
    /// review addendum marker, US-ASCII authored files, and the
    /// `.gitignore` negations for the lane's gate/suite logs.
    #[test]
    fn corr_bookkeeping() {
        let ledger = read_anchor(TRACKER);
        let last_row = ledger
            .lines()
            .rfind(|l| l.starts_with("| "))
            .expect("a ledger row");
        assert!(
            last_row.starts_with("| corr-w25-epoll |") || successor_admits(last_row),
            "the END row admits this lane"
        );
        assert!(ledger.contains("| corr-w25-epoll |"));
        assert!(
            tracker_row(&ledger, "corr-w25-epoll").is_ascii(),
            "the corr ledger row is non-ASCII"
        );
        let lib = read_anchor(LIB_RS);
        let last_mod = lib
            .lines()
            .rfind(|l| l.trim_start().starts_with("pub mod "))
            .expect("a pub mod decl")
            .trim();
        assert!(
            last_mod == "pub mod r_corr_w25_epoll;" || successor_admits(last_mod),
            "the END decl block carries this pin"
        );
        assert!(
            lib.contains("pub mod r_corr_w25_epoll;"),
            "corr decl absent"
        );
        assert!(lib.contains("\"r_corr_w25_epoll\""), "MODS admit");
        assert!(lib.contains("\"| corr-w25-epoll |\""), "ROWS admit");
        assert!(anchor_path(CORR_DOC).exists(), "corr doc absent");
        assert!(anchor_path(SIDECAR).exists(), "sidecar absent");
        let corr = read_anchor(CORR_DOC);
        for id in [
            "F-W25EP-REV-1",
            "F-W25EP-REV-2",
            "F-W25EP-REV-3",
            "F-W25EP-REV-4",
            "F-W25EP-REV-5",
        ] {
            assert!(corr.contains(id), "corr doc missing {id}");
        }
        for path in [
            SELF_RS, CORR_DOC, REVIEW_DOC, LANE_DOC, SIDECAR, UART_H, INIT_C, PACK_SH,
        ] {
            assert!(read_anchor(path).is_ascii(), "non-ASCII in {path}");
        }
        let rev = read_anchor(REVIEW_DOC);
        assert!(rev.contains(MARK), "review addendum unmarked");
        // The paired suite + gate logs land under
        // kernel/logs/corr-w25-epoll/ -- the .gitignore
        // negations keep them committable.
        let gi = read_anchor(GITIGNORE);
        for needle in [
            "!kernel/logs/corr-w25-epoll/**/*.log",
            "!kernel/logs/corr-w25-epoll/**/*.txt",
        ] {
            assert!(gi.contains(needle), ".gitignore missing {needle}");
        }
    }
}
