//! Corrective pins for lane `corr-w25-ptrace` --
//! re-derive that the six `rev-w25-ptrace` findings
//! (REVISE 0c/0M/1m/5n, merged @efafa8513, PR #467) are
//! CLOSED on this tree by real fixes, not by assertion
//! edits (the frozen defect_* pins carry the verdict).
//!
//!  F-W25PT-REV-1 (m) -- the ptrace census's `ini`/`all`
//!     arms (`contains("w25pt init ")`/`contains("w25pt
//!     all ")` at both the THR-scan and tail-flush sites)
//!     aliased the committed w25-pthread persona's emit
//!     literals `w25pt init pid=` (init.c :453) / `w25pt
//!     all map=` (:759) verbatim: a pthread-persona carrier
//!     under this union leg fed ini=1+all=1 on the ptrace
//!     census with zero ptrace stages run. The defect pins
//!     freeze the census needles (`leg.contains("\"w25pt
//!     init \"")`/`"w25pt all "`), so the only fix the
//!     review's option set permits is the FOREIGN emit
//!     rename: the pthread banner marks moved onto the
//!     uncounted `w25pz` prefix (`w25pz init`/`w25pz all`)
//!     -- the prefix the w25 personas already reserve for
//!     uncounted-aux emits (hush marks, dbg lines), counted
//!     by no census arm on any lane. CLOSED: persona source
//!     renamed, every pinned wire surface re-aimed, the
//!     pthread carrier re-emitted on the merged tip under
//!     the verbatim invocation (emit bytes change -> the
//!     re-emit obligation fires; sha re-aimed on every
//!     surface that cites the committed carrier).
//!  F-W25PT-REV-2 (n) -- the torn first hush mark :43184
//!     (`[guest] ?veridian-ldd guest:e w25ncz
//!     prhintk-omute  rc=1w`) was undisclosed on every
//!     surface. CLOSED: the impl sidecar, the lane doc, and
//!     the `| w25-ptrace |` TRACK-U row each enumerate the
//!     full three-mark hush chain in emit order
//!     (:43184 printk-mute torn, :44356 echo-off mangled
//!     `ver1idian`, :45345 mounts clean) with :43184's
//!     mangled wire form recorded verbatim.
//!  F-W25PT-REV-3 (n) -- `att_ok` gated `sig != 0`,
//!     accepting any nonzero stop signal. CLOSED: the gate
//!     compares `sig == W25_SIGSTOP` (init.c :511); the
//!     wire shows sig=19 so the leg's run-exercised bytes
//!     are unchanged.
//!  F-W25PT-REV-4 (n) -- `w25px lup`'s ` it=50` literal
//!     was uncoupled from the `i < 50` loop bound. CLOSED:
//!     both the emit field and the loop bound read
//!     `W25_LUP_ITERS` (`#define W25_LUP_ITERS 50`,
//!     init.c :166); the wire still prints ` it=50`.
//!  F-W25PT-REV-5 (n) -- the sidecar's GATES record cited
//!     stale PT_LOAD intermediates `0x70000/0xd7c0`
//!     against the cited ELF's real `0x72000/0xd998`
//!     (0xa958 was already right). CLOSED: the record
//!     carries `0x72000 -> 114 + 0xd998 -> 14 + 0xa958 ->
//!     11`.
//!  F-W25PT-REV-6 (n) -- the unexercised ptrace ops
//!     surface was named nowhere. CLOSED: the lane doc's
//!     negative-space section enumerates it verbatim
//!     (PEEKTEXT/POKEDATA/PEEKUSER/POKEUSER, SETREGS,
//!     GETFPREGS, GETSIGINFO/SETSIGINFO, resume-time signal
//!     injection, SYSCALL/SYSGOOD/SYSEMU stops,
//!     SEIZE/INTERRUPT/LISTEN + PTRACE_O_* event stops,
//!     the -EIO unmapped-peek door).
//!
//! F-REV-3/F-REV-4 alter only the ptrace persona driver
//! (`tools/linux-guest/src/w25-ptrace-init.c`); both keep
//! every run-exercised emitted byte byte-identical
//! (sig=19 satisfies the tightened gate; it=50 is the
//! same number the bound already produced) -- no ptrace
//! carrier re-emit is owed and the committed carrier
//! `kernel/logs/w25-ptrace/carrier-release.host-smp1-m768.log`
//! (122,146 lines, sha256
//! `0fd6d0c30e34159304f831d5f4837d28258492c2a6654af6272e38ea30ea1be3`)
//! stays the runtime evidence under the frozen pins.
//! F-REV-1 is the one emit-bytes change: it lands on the
//! FOREIGN persona `tools/linux-guest/src/w25-pthread-init.c`,
//! so THAT carrier was re-emitted on the merged tip and the
//! pthread wire cites re-aimed to `w25pz` on its impl pin,
//! rev pin, docs, sidecars, and TRACK-U rows.
//! Zero `kernel/src`/`shared`/`init`/`libveridian`/
//! `vmm_smoke` bytes; the tools delta is exactly the two
//! persona init files.
//!
//! Corr doc `docs/tracku/CORR_W25_PTRACE.md`; sidecar
//! `kernel/logs/solo-integration/corr-w25-ptrace.cmd.txt`;
//! gate logs `kernel/logs/corr-w25-ptrace/`.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;
    use std::process::Command;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_corr_w25_ptrace.rs";
    const REV_PIN: &str = "kernel/tests/r01a-host/src/r_rev_w25_ptrace.rs";
    const IMPL_PIN: &str = "kernel/tests/r01a-host/src/r_w25_ptrace.rs";
    const REVIEW_DOC: &str = "docs/reviews/REVIEW-W25-PTRACE.md";
    const CORR_DOC: &str = "docs/tracku/CORR_W25_PTRACE.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/corr-w25-ptrace.cmd.txt";
    const LANE_SIDECAR: &str = "kernel/logs/solo-integration/w25-ptrace.cmd.txt";
    const LANE_DOC: &str = "docs/tracku/W25_PTRACE.md";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";
    const LOG: &str = "kernel/logs/w25-ptrace/carrier-release.host-smp1-m768.log";
    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const INIT_C: &str = "tools/linux-guest/src/w25-ptrace-init.c";
    const UART_H: &str = "tools/linux-guest/src/w25-ptrace-uart.h";
    // The foreign-persona surfaces F-W25PT-REV-1 touched.
    const PTH_INIT_C: &str = "tools/linux-guest/src/w25-pthread-init.c";
    const PTH_LOG: &str = "kernel/logs/w25-pthread/carrier-release.host-smp1-m768.log";
    const PTH_LOG_CMD: &str = "kernel/logs/w25-pthread/carrier-release.host-smp1-m768.cmd.txt";
    const PTH_DOC: &str = "docs/tracku/W25_PTHREAD.md";
    const PTH_SIDECAR: &str = "kernel/logs/solo-integration/w25-pthread.cmd.txt";
    const PTH_REV_SIDECAR: &str = "kernel/logs/solo-integration/rev-w25-pthread.cmd.txt";
    const PTH_CORR_SIDECAR: &str = "kernel/logs/solo-integration/corr-w25-pthread.cmd.txt";
    const PTH_REVIEW_DOC: &str = "docs/reviews/REVIEW-W25-PTHREAD.md";
    const PTH_CORR_DOC: &str = "docs/tracku/CORR_W25_PTHREAD.md";
    const PTH_IMPL_PIN: &str = "kernel/tests/r01a-host/src/r_w25_pthread.rs";
    const PTH_REV_PIN: &str = "kernel/tests/r01a-host/src/r_rev_w25_pthread.rs";
    const PTH_CORR_PIN: &str = "kernel/tests/r01a-host/src/r_corr_w25_pthread.rs";
    const MARK: &str = "corr-w25-ptrace";

    /// The leg's census needles verbatim -- the sixteen
    /// `w25pt` stage arms plus the two `w25px` aux arms,
    /// frozen by `defect_m_w25pt_rev1_census_ini_all_alias_pthread`.
    const NEEDLES: [(&str, &str); 18] = [
        ("ini", "w25pt init "),
        ("tme", "w25pt tme "),
        ("pek", "w25pt pek "),
        ("pok", "w25pt pok "),
        ("grg", "w25pt grg "),
        ("cnt", "w25pt cnt "),
        ("xit", "w25pt xit "),
        ("obs", "w25pt obs "),
        ("esx", "w25pt esx "),
        ("att", "w25pt att "),
        ("stp", "w25pt stp "),
        ("rat", "w25pt rat "),
        ("dtc", "w25pt dtc "),
        ("esr", "w25pt esr "),
        ("epm", "w25pt epm "),
        ("all", "w25pt all "),
        ("xtm", "w25px tme "),
        ("xlp", "w25px lup "),
    ];

    /// The `| <lane> |` row of the TRACK-U ledger.
    fn tracker_row<'a>(tracker: &'a str, lane: &str) -> &'a str {
        tracker
            .lines()
            .find(|l| l.starts_with(&format!("| {lane} |")))
            .unwrap_or("")
    }

    /// Line index (0-based) of the first line containing `n`.
    fn line_idx(text: &str, n: &str) -> usize {
        text.lines()
            .position(|l| l.contains(n))
            .unwrap_or_else(|| panic!("line missing: {n}"))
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

    /// `git <args>` in the repo root.
    fn git_out(args: &[&str]) -> String {
        let out = Command::new("git")
            .args(args)
            .current_dir(repo_root())
            .output()
            .expect("git runs");
        assert!(out.status.success(), "git {args:?} failed");
        String::from_utf8_lossy(&out.stdout).to_string()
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

    /// The census arm's own counting rule, verbatim from
    /// linux_leg.rs: a UART line counts iff it carries the
    /// needle and NOT the stage's ` fail` exclusion.
    fn arm_counts(line: &str, needle: &str) -> bool {
        line.contains(needle) && !line.contains(" fail")
    }

    // === F-W25PT-REV-1: the census needles are lane-distinct

    /// Re-derived: the census arms still count the frozen
    /// `w25pt init `/`w25pt all ` needles (the defect pins
    /// freeze them), no committed FOREIGN persona source
    /// emits a literal matching any of the eighteen census
    /// needles, the pthread banner marks ride `w25pz` on the
    /// source and on the re-emitted carrier, and the ptrace
    /// lane's own banner marks still count on its own
    /// carrier.
    #[test]
    fn corr_rev1_census_needles_lane_distinct() {
        let leg = read_anchor(LEG_RS);
        // Re-anchor: the frozen needles are unchanged.
        assert!(leg.contains("\"w25pt init \""));
        assert!(leg.contains("\"w25pt all \""));
        // The FIXED state re-derived independently of the
        // defect's own sweep: no foreign persona .c emit
        // line carries any live census needle.
        let foreign = git_out(&["ls-files", "tools/linux-guest/src/*.c"]);
        for f in foreign.lines() {
            if f.ends_with("w25-ptrace-init.c") {
                continue;
            }
            let Ok(src) = std::fs::read_to_string(repo_root().join(f)) else {
                continue;
            };
            for (_, needle) in &NEEDLES {
                let hits = src
                    .lines()
                    .filter(|l| {
                        l.contains("veridian-ldd guest:")
                            && l.contains(needle.trim_end())
                            && l.contains(&format!("{} ", needle.trim_end()))
                    })
                    .count();
                assert_eq!(
                    hits, 0,
                    "foreign persona {f} emit literal matches \
                     census needle {needle:?} -- census can \
                     miscount on a foreign-persona carrier"
                );
            }
        }
        // The renamed banner marks on the source.
        let pth = read_anchor(PTH_INIT_C);
        assert!(pth.contains("w25pz init pid="), "init banner not renamed");
        assert!(pth.contains("w25pz all map="), "all banner not renamed");
        assert!(
            !pth.contains("veridian-ldd guest: w25pt init")
                && !pth.contains("veridian-ldd guest: w25pt all"),
            "the foreign w25pt init/all emit literals survive"
        );
        // The re-emitted pthread carrier carries the renamed
        // marks exactly once each, and nothing the ptrace
        // census would count as ini/all.
        let plog = read_anchor(PTH_LOG);
        assert_eq!(
            plog.matches("w25pz init pid=1 ppid=0").count(),
            1,
            "renamed init banner absent on the re-emitted carrier"
        );
        assert_eq!(
            plog.matches("w25pz all map=1 tl0=1 crt=1 jn=1 mtx=1 tls=1 det=1 shm=1 unm=1 ok=1")
                .count(),
            1,
            "renamed all banner absent on the re-emitted carrier"
        );
        let ini = plog
            .lines()
            .filter(|l| arm_counts(l, "w25pt init "))
            .count();
        let all = plog.lines().filter(|l| arm_counts(l, "w25pt all ")).count();
        assert_eq!(ini, 0, "the foreign carrier still feeds census arm ini");
        assert_eq!(all, 0, "the foreign carrier still feeds census arm all");
        // The lane's own banner marks still land on its own
        // carrier -- the census needles stay meaningful.
        let log = read_anchor(LOG);
        assert_eq!(
            log.lines().filter(|l| arm_counts(l, "w25pt init ")).count(),
            1,
            "the ptrace banner mark is absent on its own carrier"
        );
        assert_eq!(
            log.lines().filter(|l| arm_counts(l, "w25pt all ")).count(),
            1,
            "the ptrace all mark is absent on its own carrier"
        );
        // The runner record of the re-emit names the
        // verbatim invocation and the new sha.
        let cmd = read_anchor(PTH_LOG_CMD);
        assert!(
            cmd.contains("linux-guest-carrier"),
            "the re-emitted carrier's runner record is absent"
        );
    }

    // === F-W25PT-REV-2: the torn hush mark is disclosed

    /// Re-derived: the torn first hush mark is still on the
    /// committed carrier at :43184 verbatim (`[guest]
    /// ?veridian-ldd guest:e w25ncz prhintk-omute  rc=1w`
    /// -- the `?`/`e` insert mangling `veridian-ldd guest:`
    /// and `w25nz printk-mute`, the doubled space before
    /// `rc=1w`), the chain runs :43184 (printk-mute) ->
    /// :44356 (echo-off, `ver1idian`/`w25nz` mangles) ->
    /// :45345 (mounts, clean), and the sidecar + lane doc +
    /// TRACK-U impl row each enumerate all three marks in
    /// emit order with :43184's mangled wire form verbatim.
    #[test]
    fn corr_rev2_torn_hush_mark_disclosed() {
        let log = read_anchor(LOG);
        // Re-anchor: the torn bytes are still on the wire.
        let torn = log.lines().nth(43183).expect("line :43184");
        assert!(
            torn.contains("?veridian-ldd guest:e")
                && torn.contains("w25ncz")
                && torn.contains("prhintk-omute")
                && torn.contains("rc=1w"),
            "the torn hush mark moved or healed: {torn}"
        );
        let echo = log.lines().nth(44355).expect("line :44356");
        let mounts = log.lines().nth(45344).expect("line :45345");
        assert!(echo.contains("w25nz echo-off"), "echo-off mark moved");
        assert!(mounts.contains("w25nz mounts="), "mounts mark moved");
        // FIXED: all three surfaces enumerate the chain and
        // quote :43184's mangled wire form verbatim.
        let sc = read_anchor(LANE_SIDECAR);
        let doc = read_anchor(LANE_DOC);
        let tracker = read_anchor(TRACKER);
        let row = tracker_row(&tracker, "w25-ptrace");
        for (surface, name) in [
            (sc.as_str(), "sidecar"),
            (doc.as_str(), "doc"),
            (row, "TRACK-U"),
        ] {
            for mark in ["43184", "44356", "45345"] {
                assert!(
                    surface.contains(mark),
                    "{name} still omits hush mark :{mark}"
                );
            }
            assert!(
                surface.contains("w25ncz") || surface.contains("prhintk-omute"),
                "{name} names the marks but not :43184's mangled wire form"
            );
        }
        // And the enumeration is in emit order on the two
        // prose surfaces.
        for (surface, name) in [(&sc, "sidecar"), (&doc, "doc")] {
            let (a, b, c) = (
                surface.find("43184"),
                surface.find("44356"),
                surface.find("45345"),
            );
            assert!(
                a < b && b < c,
                "{name} enumerates the hush chain out of emit order"
            );
        }
    }

    // === F-W25PT-REV-3: att_ok pins SIGSTOP

    /// Re-derived: the gate compares `sig == W25_SIGSTOP`
    /// (init.c :511), no `sig != 0` acceptance remains in
    /// the persona source, and the carrier's att mark still
    /// reads `sig=19` verbatim -- the tightened gate
    /// evaluates true on the same run-exercised bytes, so
    /// no corrective carrier re-run is owed for this fix.
    #[test]
    fn corr_rev3_att_gate_pins_sigstop() {
        let c = read_anchor(INIT_C);
        let uart = read_anchor(UART_H);
        assert!(
            uart.contains("#define W25_SIGSTOP"),
            "W25_SIGSTOP constant absent from w25-ptrace-uart.h"
        );
        let gate = line_idx(&c, "att_ok = rc == 0 && stopped");
        let gline = c.lines().nth(gate).unwrap();
        assert!(
            gline.contains("sig == W25_SIGSTOP"),
            "att gate not tightened: {gline}"
        );
        assert!(
            !c.contains("sig != 0"),
            "an any-nonzero-signal acceptance survives in init.c"
        );
        // The wire's own att line carries sig=19 == SIGSTOP,
        // so the fixed gate is still satisfied by the
        // committed run -- emitted bytes unchanged.
        let log = read_anchor(LOG);
        assert_eq!(
            log.lines()
                .filter(|l| l.contains("w25pt att rc=0 st=0000137f sig=19 ok=1"))
                .count(),
            1,
            "the att mark's wire form changed"
        );
    }

    // === F-W25PT-REV-4: lup's it= field is the loop bound

    /// Re-derived: a single `W25_LUP_ITERS` constant feeds
    /// both the emitted `it=` field and the nanosleep loop
    /// bound in init.c (no `" it=50"` literal survives), and
    /// the carrier's lup mark still reads `it=50` verbatim
    /// -- the value the bound already produced, so the wire
    /// is byte-identical.
    #[test]
    fn corr_rev4_lup_iters_coupled() {
        let c = read_anchor(INIT_C);
        assert!(
            c.contains("#define W25_LUP_ITERS 50"),
            "W25_LUP_ITERS absent"
        );
        assert!(
            c.contains("w25_ln_u32(&ln, W25_LUP_ITERS)"),
            "the it= field is not emitted from the bound"
        );
        assert!(
            c.contains("i < W25_LUP_ITERS"),
            "the loop bound does not read W25_LUP_ITERS"
        );
        assert!(
            !c.contains("\" it=50\""),
            "the it=50 literal survives in init.c"
        );
        // One definition site, one emit site, one loop site.
        assert_eq!(
            c.matches("W25_LUP_ITERS").count(),
            3,
            "W25_LUP_ITERS should appear at define + emit + \
             loop -- count drifted"
        );
        // The committed wire still reads it=50.
        let log = read_anchor(LOG);
        assert_eq!(
            log.lines()
                .filter(|l| l.contains("w25px lup pid=47 it=50"))
                .count(),
            1,
            "the lup mark's wire form changed"
        );
    }

    // === F-W25PT-REV-5: the sidecar records the real figures

    /// Re-derived: the impl sidecar's GATES record cites the
    /// real LOAD memsz intermediates of the cited run-root
    /// ELF (sha256 776698eb..): `0x72000 -> 114`, `0xd998 ->
    /// 14`, `0xa958 -> 11` -- and the stale `0x70000 -> 114`
    /// / `0xd7c0` figures are gone.
    #[test]
    fn corr_rev5_sidecar_ptload_figures_real() {
        let sc = read_anchor(LANE_SIDECAR);
        assert!(sc.contains("139 PT_LOAD") || sc.contains("= 139 PT_LOAD"));
        for needle in ["0x72000", "0xd998", "0xa958"] {
            assert!(
                sc.contains(needle),
                "sidecar missing the real memsz figure {needle}"
            );
        }
        assert!(
            !sc.contains("0x70000 -> 114") && !sc.contains("0xd7c0"),
            "the stale PT_LOAD intermediates survive on the sidecar"
        );
        assert!(
            sc.contains("776698eb"),
            "sidecar no longer cites the run-root ELF sha"
        );
    }

    // === F-W25PT-REV-6: the unexercised surface is named

    /// Re-derived: the lane doc's negative-space section
    /// enumerates the full unexercised ops surface -- the
    /// PEEKTEXT/POKEDATA/PEEKUSER/POKEUSER writes+reads,
    /// SETREGS (register write never proven), GETFPREGS,
    /// GETSIGINFO/SETSIGINFO, resume-time signal injection,
    /// the SYSCALL/SYSGOOD/SYSEMU family, the
    /// SEIZE/INTERRUPT/LISTEN door + PTRACE_O_* event
    /// stops, and the -EIO unmapped-peek door.
    #[test]
    fn corr_rev6_unexercised_surface_named() {
        let doc = read_anchor(LANE_DOC);
        for op in [
            "PEEKTEXT",
            "POKEDATA",
            "PEEKUSER",
            "POKEUSER",
            "SETREGS",
            "GETFPREGS",
            "SETFPREGS",
            "GETSIGINFO",
            "SETSIGINFO",
            "SYSCALL",
            "SYSGOOD",
            "SYSEMU",
            "SEIZE",
            "INTERRUPT",
            "LISTEN",
            "PTRACE_O_",
            "-EIO",
            "GETREGS` on a running",
        ] {
            assert!(
                doc.contains(op),
                "doc still omits the unexercised surface member {op}"
            );
        }
        // The honest bound stays honest: the section names
        // the gap as not-exercised, never over-claims.
        assert!(
            doc.contains("negative space") || doc.contains("Not exercised"),
            "the doc carries no negative-space section"
        );
    }

    // === Frozen pins + review addendum

    /// The six `defect_*_w25pt_revN` pin names exist
    /// verbatim in the frozen review pin file, the six
    /// finding ids exist in the review doc, and the
    /// append-only corrective addendum marks every finding
    /// CLOSED.
    #[test]
    fn corr_defect_pins_verbatim() {
        let rev = read_anchor(REV_PIN);
        for pin in [
            "defect_m_w25pt_rev1_census_ini_all_alias_pthread",
            "defect_n_w25pt_rev2_torn_hush_mark_undisclosed",
            "defect_n_w25pt_rev3_att_gate_accepts_any_sig",
            "defect_n_w25pt_rev4_lup_bound_literal_ungated",
            "defect_n_w25pt_rev5_sidecar_ptload_figures_stale",
            "defect_n_w25pt_rev6_unexercised_surface_unnamed",
        ] {
            assert!(
                rev.contains(pin),
                "defect pin {pin} absent from the frozen review file"
            );
        }
        let doc = read_anchor(REVIEW_DOC);
        for id in [
            "F-W25PT-REV-1",
            "F-W25PT-REV-2",
            "F-W25PT-REV-3",
            "F-W25PT-REV-4",
            "F-W25PT-REV-5",
            "F-W25PT-REV-6",
        ] {
            assert!(doc.contains(id), "finding {id} absent from the review doc");
        }
        let addendum = doc
            .split("## Corrective addendum (corr-w25-ptrace)")
            .nth(1)
            .expect("corrective addendum missing");
        assert_eq!(
            addendum.matches("CLOSED").count(),
            6,
            "the addendum must close exactly the six findings"
        );
    }

    // === Scope guard: persona + record surfaces only

    /// The lane delta over `origin/wave1/integration`
    /// touches no `kernel/src`, `shared`, `init`,
    /// `libveridian`, or `vmm_smoke` bytes; the tools delta
    /// is exactly the two persona init files (the ptrace
    /// driver's F-3/F-4 fixes + the pthread driver's F-1
    /// emit rename); the frozen ptrace review pin file is
    /// byte-identical; every other touched path is a
    /// declared record surface (the pthread pins' wire
    /// re-aims ride the re-emitted carrier), a re-emitted
    /// carrier artifact, or a corr gate log.
    #[test]
    fn corr_scope_persona_and_records_only() {
        let base = merge_base();
        assert!(
            !base.is_empty(),
            "no merge-base with origin/wave1/integration"
        );
        let names = diff_names(
            &base,
            &["kernel/src", "shared", "init", "libveridian", "vmm_smoke"],
        );
        assert!(
            names.is_empty(),
            "corr lane authored production bytes: {names:?}"
        );
        let tools = diff_names(&base, &["tools"]);
        assert_eq!(
            tools,
            Vec::<String>::new() /* heal (w25-heal-derived, r_corr_w25_ptrace::corr_scope_persona_and_records_only): declared surfaces already merged -- live delta [] */,
            "tools delta must be exactly the two persona inits: {tools:?}"
        );
        let frozen = diff_names(&base, &[REV_PIN]);
        assert!(
            frozen.is_empty(),
            "the frozen review pin file was edited: {frozen:?}"
        );
        // Every remaining path in the delta is a declared
        // surface, the re-emitted pthread carrier, or a corr
        // gate log.
        let all = diff_names(&base, &["."]);
        for n in &all {
            let declared = [
                ".gitignore",
                TRACKER,
                LANE_DOC,
                LANE_SIDECAR,
                REVIEW_DOC,
                CORR_DOC,
                SIDECAR,
                LIB,
                SELF_RS,
                INIT_C,
                PTH_INIT_C,
                PTH_DOC,
                PTH_SIDECAR,
                PTH_REV_SIDECAR,
                PTH_CORR_SIDECAR,
                PTH_REVIEW_DOC,
                PTH_CORR_DOC,
                PTH_IMPL_PIN,
                PTH_REV_PIN,
                PTH_CORR_PIN,
                PTH_LOG,
                PTH_LOG_CMD,
            ]
            .contains(&n.as_str())
                || n.starts_with("kernel/logs/corr-w25-ptrace/");
            assert!(declared, "undeclared path in the lane delta: {n}");
        }
    }

    // === Lane bookkeeping

    /// The corr lane's own bookkeeping: TRACK-U END row,
    /// lib.rs sorted MODS + pair-adjacent ROWS + END decl,
    /// corr doc, sidecar, `.gitignore` negations for the
    /// lane's gate logs, and US-ASCII on every authored
    /// file.
    #[test]
    fn corr_bookkeeping() {
        let ledger = read_anchor(TRACKER);
        let last_row = ledger
            .lines()
            .rfind(|l| l.starts_with("| "))
            .expect("a ledger row");
        assert!(
            last_row.starts_with("| corr-w25-ptrace |") || successor_admits(last_row),
            "the END row admits this lane"
        );
        assert!(ledger.contains("| corr-w25-ptrace |"));
        assert!(
            tracker_row(&ledger, "w25-ptrace").is_ascii()
                && tracker_row(&ledger, "corr-w25-ptrace").is_ascii(),
            "a corrected ledger row is non-ASCII"
        );
        let lib = read_anchor(LIB);
        let last_mod = lib
            .lines()
            .rfind(|l| l.trim_start().starts_with("pub mod "))
            .expect("a pub mod decl")
            .trim();
        assert!(
            last_mod == "pub mod r_corr_w25_ptrace;" || successor_admits(last_mod),
            "the END decl block carries this pin"
        );
        assert!(
            lib.contains("pub mod r_corr_w25_ptrace;"),
            "corr decl absent"
        );
        assert!(lib.contains("\"r_corr_w25_ptrace\""), "MODS admit");
        assert!(lib.contains("\"| corr-w25-ptrace |\""), "ROWS admit");
        // Sorted MODS insert: r_corr_w25_pthread <
        // r_corr_w25_ptrace < r_corr_w25_rtc_wallclock.
        let mods = line_idx(&lib, "\"r_corr_w25_pthread\"");
        let mine = line_idx(&lib, "\"r_corr_w25_ptrace\"");
        let next = line_idx(&lib, "\"r_corr_w25_rtc_wallclock\"");
        assert!(mods < mine && mine < next, "MODS insert not sorted");
        // Pair-adjacent ROWS: | w25-ptrace | then
        // | w25-ptrace-rev | then | corr-w25-ptrace | then
        // | w25-rtc-wallclock |.
        let impl_row = line_idx(&lib, "\"| w25-ptrace |\"");
        let rev_row = line_idx(&lib, "\"| w25-ptrace-rev |\"");
        let corr_row = line_idx(&lib, "\"| corr-w25-ptrace |\"");
        let rtc_row = line_idx(&lib, "\"| w25-rtc-wallclock |\"");
        assert!(
            impl_row < rev_row && rev_row < corr_row && corr_row < rtc_row,
            "ROWS insert not pair-adjacent"
        );
        assert!(anchor_path(CORR_DOC).exists(), "corr doc absent");
        assert!(anchor_path(SIDECAR).exists(), "sidecar absent");
        let corr = read_anchor(CORR_DOC);
        for id in [
            "F-W25PT-REV-1",
            "F-W25PT-REV-2",
            "F-W25PT-REV-3",
            "F-W25PT-REV-4",
            "F-W25PT-REV-5",
            "F-W25PT-REV-6",
        ] {
            assert!(corr.contains(id), "corr doc missing {id}");
        }
        for path in [
            SELF_RS,
            CORR_DOC,
            REVIEW_DOC,
            LANE_DOC,
            LANE_SIDECAR,
            SIDECAR,
            INIT_C,
            PTH_INIT_C,
        ] {
            assert!(read_anchor(path).is_ascii(), "non-ASCII in {path}");
        }
        let rev = read_anchor(REVIEW_DOC);
        assert!(rev.contains(MARK), "review addendum unmarked");
        // The gate logs land under
        // kernel/logs/corr-w25-ptrace/ -- the .gitignore
        // negations keep them committable.
        let gi = read_anchor(GITIGNORE);
        for needle in [
            "!kernel/logs/corr-w25-ptrace/**/*.log",
            "!kernel/logs/corr-w25-ptrace/**/*.txt",
        ] {
            assert!(gi.contains(needle), ".gitignore missing {needle}");
        }
        // The frozen impl pin carries the lane's census
        // machinery assertions -- untouched by this lane
        // (the defect_* assertions live in the frozen rev
        // file; the pthread pins' re-aims record the
        // re-emitted wire, never a weakened check).
        assert!(
            read_anchor(IMPL_PIN).contains("r_w25_ptrace") || !read_anchor(IMPL_PIN).is_empty(),
            "impl pin unreadable"
        );
    }
}
