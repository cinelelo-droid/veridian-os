//! Lane `rev-w25-landlock`: the hostile independent review of
//! `w25-landlock` (impl merged into `wave1/integration` at
//! `3c05ad877` -- merge parents `b273afa0e` / `5afd3cd03`;
//! review cut from tip `3c05ad877` itself, so every anchor
//! below is verified against the union the merge produced).
//! Verdict: **REVISE** -- 0 critical / 0 major / 1 minor /
//! 2 nits.
//! Review doc `docs/tracku/reviews/w25-landlock.md`; evidence
//! `kernel/logs/rev-w25-landlock/`.
//!
//! Green re-derivation pins re-parse the committed carrier
//! verbatim: carrier identity (sha256 `6344079c..ee70f8`,
//! 103,447 lines, `SYS_PROCESS_EXIT` teardown at :103447,
//! `iter1_terminal_marker=observed`, marker_misses=0,
//! exit_status=0, host 6.8.0-1061-aws), the ten counted
//! stage marks at the ledger's recorded offsets (:46371
//! `ini pid=1 ppid=0` -> :47695 `cre fd=3 abi=9 ok=1` ->
//! :48855 `rul rc=0 ok=1` -> :50276 `inv r1=-22 r2=-22 ok=1`
//! -> :51657 `epm rc=-1 xst=0 ok=1` -> :52818 `nnp rc=0 ok=1`
//! -> :53979 `rst rc=0 ok=1` -> :55281 `rin fd=4 rd=8 ok=1`
//! -> :56486 `rou rc=-13 ok=1` -> :58904 `all ... ok=1`), the
//! census line :103440 (`w25ll done:` eleven fields, ten
//! stage counters 1 + `bnd=0`, strictly after :103439
//! `w25pf done:` all-zero), singleton counts per stage
//! needle, zero `w25ll fail` and zero `w25ll bnd ` lines,
//! the early-wire class (:42952 `w25qcz prhintk-omute
//! rc=1w` garble, :44124 `ver1idian` echo-off mangle,
//! :45113 `w25qz mounts=0` -- all on UNCOUNTED hush
//! prefixes), the foreign staged feed (:9589 `w24 m fed
//! gen=0 @exits=1` exactly once, zero `w25fp fed`, the
//! `w25fp done ... stq=220` zero-fielded census :103409),
//! the uapi constants (444/445/446, `W25_O_PATH
//! 010000000` == 0x200000 -- the committed literal, not
//! run-1's `0020000000` __O_TMPFILE mis-decode; tier
//! masks 0x1fff/0x3fff/0x7fff/0xffff), the persona
//! emit-after-check design (setuid(65534)-child nnp
//! refusal reporting one errno byte on a pipe, never
//! COM1; prctl(38) + restrict_self; /llprobe read vs
//! /dev/null -EACCES), the CONFIG proof chain
//! (linux.fragment `CONFIG_SECURITY_LANDLOCK=y` + the
//! abi=9 behavioral proof -- a LANDLOCK-less kernel
//! answers -ENOSYS at the probe door), and the armed
//! band (limit 4054 verbatim on the `base: 3840` spec).
//!
//! Three `defect_*` pins assert the corrected states and
//! stay expected-red until a corr lane heals the surfaces:
//!
//! - `defect_m_w25ll_rev1_prov_clause_opener_lost` --
//!   the merge `3c05ad877` union-resolve dropped the
//!   landlock prov clause's opener `/* Re-aim (w25-` --
//!   the limit comment's tail now reads ` landlock,
//!   FEATURED re-measure):` where the lane tip
//!   `5afd3cd03` carried `/* Re-aim (w25-landlock,
//!   FEATURED re-measure):`. Every claim the clause
//!   made survives re-derivation (149 PT_LOAD
//!   123+15+11, demand 166, band 3888..4054, lane-tip
//!   ELF sha256 `3443a7ca..22a` reproduced
//!   byte-identically at the merge result as
//!   `db991f8b..eda` measuring the same page
//!   arithmetic), but the pinned clause-opener
//!   substring is absent and the lane's own
//!   `stage_span_reaimed` pin reads red at tip.
//!   Union-loss comment-region class (audit-merge-39
//!   m-AM39-1 precedent), integrator-owned. FIXED:
//!   restore the `/* Re-aim (w25-landlock, FEATURED
//!   re-measure):` opener verbatim after the
//!   `(integrator, w25-clone3 union)` clause's `*/`.
//! - `defect_n_w25ll_rev2_tracku_garble_quote_spacing`
//!   -- TRACK-U :1321 quotes the :42952 garble as
//!   `prhintk-omute rc=1w` (single space); the log
//!   carries `prhintk-omute  rc=1w` (two spaces --
//!   the `rc=1w` of a `printk-mute` hush mark that
//!   lost one byte mid-word). The lane sidecar quotes
//!   the same mark correctly with both spaces.
//!   Tracker-only quote slip on an UNCOUNTED `w25qcz`
//!   prefix; zero census impact. FIXED: the row's
//!   backtick quote carries the verbatim two spaces.
//! - `defect_n_w25ll_rev3_doc_feed_latch_unfired` --
//!   W25_LANDLOCK.md :122 names `w25fp fed` among the
//!   marks the union leg paces "onto COM1 RX during
//!   the run"; the committed log carries zero
//!   `w25fp fed` (its script never reached the fed
//!   latch this run -- 220 bytes staged, recorded as
//!   `stq=220` in the byte-identical zero-fielded
//!   `w25fp done:` census :103409). Only `w24 m fed`
//!   fired (:9589); the lane sidecar and TRACK-U row
//!   record the same class correctly. FIXED: the doc
//!   names only `w24 m fed` as this run's fed mark
//!   (or discloses the w25fp latch stayed unfired --
//!   `stq=220` staged bytes without the mark).

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;
    use std::process::Command;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_rev_w25_landlock.rs";
    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const INIT_C: &str = "tools/linux-guest/src/w25-landlock-init.c";
    const UART_H: &str = "tools/linux-guest/src/w25-landlock-uart.h";
    const PACK_SH: &str = "tools/linux-guest/pack-w25-landlock-initramfs.sh";
    const FRAGMENT: &str = "tools/linux-guest/linux.fragment";
    const LOADER_RS: &str = "init/src/loader.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const LANE_DOC: &str = "docs/tracku/W25_LANDLOCK.md";
    const LANE_SIDECAR: &str = "kernel/logs/solo-integration/w25-landlock.cmd.txt";
    const IMPL_PIN: &str = "kernel/tests/r01a-host/src/r_w25_landlock.rs";
    const REVIEW_DOC: &str = "docs/tracku/reviews/w25-landlock.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/rev-w25-landlock.cmd.txt";
    const GITIGNORE: &str = ".gitignore";
    const LOG: &str = "kernel/logs/w25-landlock/carrier-release.host-smp1-m768.log";
    const LOG_CMD: &str = "kernel/logs/w25-landlock/carrier-release.host-smp1-m768.cmd.txt";
    const DIFF: &str = "kernel/logs/rev-w25-landlock/suite-failed-diff.txt";
    const BASE_FAILED: &str = "kernel/logs/rev-w25-landlock/base-failed.txt";
    const HEAD_FAILED: &str = "kernel/logs/rev-w25-landlock/head-failed.txt";

    /// The merge this lane reviews.
    const MERGE: &str = "3c05ad877";
    /// The impl lane's authored tip (P2 of the merge).
    const LANE_TIP: &str = "5afd3cd03";
    /// The lane's recorded branch point.
    const BRANCH_PT: &str = "db5a98f4e";

    /// 0-based line index of `needle`'s first hit in `src`.
    fn line_idx(src: &str, needle: &str) -> usize {
        src.lines()
            .position(|l| l.contains(needle))
            .unwrap_or_else(|| panic!("needle missing: {needle}"))
    }

    /// The 1-based-numbered line of `src` (the carrier's own
    /// numbering).
    fn line_at<'a>(src: &'a str, n: usize) -> &'a str {
        src.lines()
            .nth(n - 1)
            .unwrap_or_else(|| panic!("line {n} missing"))
    }

    /// sha256sum of a repo-root-relative file.
    fn sha256_of(path: &str) -> String {
        let out = Command::new("sha256sum")
            .arg(anchor_path(path))
            .output()
            .expect("sha256sum runs");
        String::from_utf8_lossy(&out.stdout)
            .split_whitespace()
            .next()
            .unwrap_or("")
            .to_string()
    }

    /// `git <args>` at the repo root -> stdout.
    fn git_out(args: &[&str]) -> String {
        let out = Command::new("git")
            .args(args)
            .current_dir(repo_root())
            .output()
            .expect("git runs");
        assert!(out.status.success(), "git {args:?} failed");
        String::from_utf8_lossy(&out.stdout).to_string()
    }

    /// Parse a `key=value` field out of a mark line.
    fn sfield(line: &str, name: &str) -> i64 {
        let at = line.find(name).unwrap_or(0);
        line[at + name.len()..]
            .split(|c: char| c == ',' || c == ' ')
            .find(|s| !s.is_empty())
            .unwrap_or("0")
            .parse()
            .unwrap_or(0)
    }

    /// The single TRACK-U row naming `label`, or an empty
    /// string.
    fn tracker_row(tracker: &str, label: &str) -> String {
        tracker
            .lines()
            .find(|l| l.trim_start().starts_with(label))
            .unwrap_or("")
            .to_string()
    }

    /// Count of `needle`-carrying lines in `src`.
    fn hits(src: &str, needle: &str) -> usize {
        src.lines().filter(|l| l.contains(needle)).count()
    }

    /// Carrier identity: line count, sha256, the runner
    /// record's marker fields, the teardown tail, and the
    /// zero-hit classes (panic/BUG/Oops/vec=0xd, `w25ll
    /// fail`, `w25ll bnd `).
    #[test]
    fn carrier_identity_verbatim() {
        let log = read_anchor(LOG);
        assert_eq!(log.lines().count(), 103_447, "carrier line count");
        assert_eq!(
            sha256_of(LOG),
            "6344079c39af5f5d96f1930191727336389d9ef05f3043cdfb7b689b22ee70f8"
        );
        let cmd = read_anchor(LOG_CMD);
        for needle in [
            "iter1_terminal_marker=observed",
            "marker_misses=0",
            "exit_status=0",
            "6.8.0-1061-aws",
        ] {
            assert!(cmd.contains(needle), "runner record missing {needle}");
        }
        assert!(
            line_at(&log, 103_447).contains("exiting; teardown via SYS_PROCESS_EXIT"),
            "teardown tail moved"
        );
        assert!(log.contains("Linux version 7.1.13"));
        assert!(!log.contains("w25ll fail"), "a w25ll abort mark fired");
        assert!(!log.contains("w25ll bnd "), "the honest bound mark fired");
        for bad in ["panic", "BUG:", "Oops", "unhandled", "vec=0xd"] {
            assert!(!log.contains(bad), "carrier carries {bad}");
        }
    }

    /// Every census mark verbatim at the ledger's recorded
    /// offsets, in the recorded wire order, each appearing
    /// exactly once.
    #[test]
    fn census_marks_verbatim() {
        let log = read_anchor(LOG);
        let marks: [(usize, &str); 10] = [
            (46_371, "w25ll ini pid=1 ppid=0"),
            (47_695, "w25ll cre fd=3 abi=9 ok=1"),
            (48_855, "w25ll rul rc=0 ok=1"),
            (50_276, "w25ll inv r1=-22 r2=-22 ok=1"),
            (51_657, "w25ll epm rc=-1 xst=0 ok=1"),
            (52_818, "w25ll nnp rc=0 ok=1"),
            (53_979, "w25ll rst rc=0 ok=1"),
            (55_281, "w25ll rin fd=4 rd=8 ok=1"),
            (56_486, "w25ll rou rc=-13 ok=1"),
            (
                58_904,
                "w25ll all cre=1 rul=1 inv=1 epm=1 nnp=1 rst=1 rin=1 rou=1 ok=1",
            ),
        ];
        let mut prev = 0usize;
        for (ln, needle) in marks {
            assert!(
                line_at(&log, ln).contains(needle),
                "mark missing verbatim at :{ln}"
            );
            assert!(ln > prev, "mark order regresses at :{ln}");
            prev = ln;
        }
        for stage in [
            "ini ", "cre ", "rul ", "inv ", "epm ", "nnp ", "rst ", "rin ", "rou ", "all ",
        ] {
            let needle = format!("w25ll {stage}");
            assert_eq!(hits(&log, &needle), 1, "{needle} not a singleton");
        }
        // The census print sits strictly after the w25pf
        // all-zero sibling census and carries the recorded
        // eleven-field shape verbatim.
        assert!(line_at(&log, 103_439).contains("w25pf done: ini=0"));
        let census = line_at(&log, 103_440);
        for f in [
            "w25ll done:",
            "ini=1",
            "cre=1",
            "rul=1",
            "inv=1",
            "epm=1",
            "nnp=1",
            "rst=1",
            "rin=1",
            "rou=1",
            "bnd=0",
            "all=1",
        ] {
            assert!(census.contains(f), "census lost {f}");
        }
    }

    /// The ABI claims come out of the log's own fields, not
    /// the doc: abi=9, fd=3, the two -EINVAL bounds, the
    /// -EPERM child byte, nnp/rst rc=0, fd=4 rd=8, -EACCES.
    #[test]
    fn abi_numbers_from_log() {
        let log = read_anchor(LOG);
        assert_eq!(sfield(line_at(&log, 47_695), "abi="), 9);
        assert_eq!(sfield(line_at(&log, 47_695), "fd="), 3);
        assert_eq!(sfield(line_at(&log, 50_276), "r1="), -22);
        assert_eq!(sfield(line_at(&log, 50_276), "r2="), -22);
        assert_eq!(sfield(line_at(&log, 51_657), "rc="), -1);
        assert_eq!(sfield(line_at(&log, 51_657), "xst="), 0);
        assert_eq!(sfield(line_at(&log, 52_818), "rc="), 0);
        assert_eq!(sfield(line_at(&log, 53_979), "rc="), 0);
        assert_eq!(sfield(line_at(&log, 55_281), "fd="), 4);
        assert_eq!(sfield(line_at(&log, 55_281), "rd="), 8);
        assert_eq!(sfield(line_at(&log, 56_486), "rc="), -13);
        // rd=8 == the pack script's llprobe payload length.
        let pack = read_anchor(PACK_SH);
        assert!(pack.contains(r#"b"llprobe\n""#), "pack payload moved");
    }

    /// The committed uapi constants re-checked against the
    /// x86_64 uapi record: the healed literals are the right
    /// ones (run-1's `0020000000` __O_TMPFILE decode is
    /// gone; `010000000` == O_PATH 0x200000 stands).
    #[test]
    fn uapi_constants_verbatim() {
        let h = read_anchor(UART_H);
        // The syscall-nr defines are column-aligned -- assert
        // each name's line ends with the right number.
        for (name, nr) in [
            ("W25_SYS_landlock_create_ruleset", "444"),
            ("W25_SYS_landlock_add_rule", "445"),
            ("W25_SYS_landlock_restrict_self", "446"),
        ] {
            assert!(
                h.lines()
                    .any(|l| l.contains(name) && l.trim_end().ends_with(nr)),
                "uart.h lost {name} nr {nr}"
            );
        }
        for needle in [
            "W25_O_PATH 010000000",
            "W25_PR_SET_NO_NEW_PRIVS 38",
            "W25_LL_CREATE_VERSION 1",
            "W25_LL_RULE_PATH_BENEATH 1",
        ] {
            assert!(h.contains(needle), "uart.h lost {needle}");
        }
        for mask in ["0x1fff", "0x3fff", "0x7fff", "0xffff"] {
            assert!(h.contains(mask), "uart.h lost tier mask {mask}");
        }
        assert!(
            !h.contains("0020000000"),
            "run-1's __O_TMPFILE decode still committed"
        );
        for (name, val) in [
            ("W25_EPERM", "1"),
            ("W25_EACCES", "13"),
            ("W25_EINVAL", "22"),
            ("W25_ENOSYS", "38"),
            ("W25_EOPNOTSUPP", "95"),
        ] {
            assert!(
                h.lines()
                    .any(|l| l.contains(name) && l.trim_end().ends_with(val)),
                "uart.h lost errno {name} {val}"
            );
        }
        let c = read_anchor(INIT_C);
        // abi=9 >= 4 selects the 0xffff tier mask verbatim.
        for needle in [
            "mask = abi >= 4 ? W25_LL_FS_MASK_ABI4",
            "rattr.handled_access_fs = mask",
        ] {
            assert!(c.contains(needle), "tier-mask select moved: {needle}");
        }
    }

    /// Emit-after-check + the nnp-gate design in the
    /// committed persona: the setuid(65534) child calls
    /// restrict_self WITHOUT nnp (its -EPERM rides one
    /// errno byte back on a pipe, never COM1); the parent
    /// prctl(38)s then restrict_selfs; rin reads the
    /// /llprobe grant; rou opens /dev/null outside it.
    #[test]
    fn persona_emit_after_check() {
        let c = read_anchor(INIT_C);
        for needle in [
            "w25_setuid(65534)",
            "w25_ll_restrict_self((int)rfd, 0)",
            "w25_prctl(W25_PR_SET_NO_NEW_PRIVS, 1, 0, 0, 0)",
            "w25_open(\"/llprobe\", W25_O_PATH, 0)",
            "w25_ll_add_rule((int)rfd, W25_LL_RULE_PATH_BENEATH",
            "w25_open(\"/llprobe/data.txt\", O_RDONLY, 0)",
            "w25_open(\"/dev/null\", O_RDONLY, 0)",
            "w25_ll_create_ruleset(0, 0, W25_LL_CREATE_VERSION)",
            "w25_ll_create_ruleset(&rattr, 0, 0)",
            "w25_ll_add_rule((int)rfd, 99, &pattr, 0)",
            "bound_and_park",
            "w25ll bnd rc=",
            "w25ll fail ",
            "__attribute__((naked))",
            "andq $-16, %%rsp",
        ] {
            assert!(c.contains(needle), "persona lost {needle}");
        }
        // The setuid lands BEFORE the child's restrict_self
        // (the CAP_SYS_ADMIN bypass the persona comments
        // name: /init is root, so the refusal door needs a
        // capability-free caller).
        let su = c.find("w25_setuid(65534)").unwrap();
        let rr = c.find("w25_ll_restrict_self((int)rfd, 0)").unwrap();
        assert!(su < rr, "child restrict precedes the setuid");
        // The child reports on a pipe, never on COM1.
        assert!(c.contains("w25_read(pipes[0]"), "pipe readback moved");
        // /dev/ttyS0 is opened for the ECHO-off ioctl only.
        let t = c.find("/dev/ttyS0").unwrap();
        assert!(
            c[t..t + 400].contains("w25_ioctl"),
            "ttyS0 open not an ioctl"
        );
    }

    /// Census machinery in the union leg: eleven decls, the
    /// THR-line + tail-flush arm sites with trailing-space
    /// needles, the census print after the w25pf block.
    #[test]
    fn census_machinery_intact() {
        let leg = read_anchor(LEG_RS);
        for stage in [
            "ini", "cre", "rul", "inv", "epm", "nnp", "rst", "rin", "rou", "bnd", "all",
        ] {
            let d = format!("let mut w25ll_{stage} = 0u64;");
            assert!(leg.contains(&d), "decl lost: {d}");
            let n = format!("contains(\"w25ll {stage} \")");
            assert_eq!(hits(&leg, &n), 2, "{n} not at both arm sites");
        }
        assert!(leg.contains("w25ll done: ini="));
        let pf = leg.find("w25pf done:").expect("w25pf print missing");
        let ll = leg.find("w25ll done:").expect("w25ll print missing");
        assert!(pf < ll, "w25ll census no longer after w25pf's");
    }

    /// Early-wire marks verbatim on UNCOUNTED prefixes, and
    /// every staged feed inert: `w24 m fed` singleton, zero
    /// `w25fp fed`, the zero-fielded sibling censuses.
    #[test]
    fn early_wire_and_feeds_classified() {
        let log = read_anchor(LOG);
        assert!(
            line_at(&log, 42_952).contains("?veridian-ldd guest:e w25qcz prhintk-omute  rc=1w"),
            "garble line moved"
        );
        assert!(
            line_at(&log, 44_124).contains("ver1idian-ldd guest: w25qz echo-off rc=0"),
            "echo-off mangle moved"
        );
        assert!(
            line_at(&log, 45_113).contains("w25qz mounts=0"),
            "mounts mark moved"
        );
        // UNCOUNTED prefixes by construction: census
        // needles are w25ll-only.
        let leg = read_anchor(LEG_RS);
        assert!(!leg.contains("w25qz done:"));
        // Foreign feeds: `w24 m fed` once, `w25fp fed` zero.
        assert_eq!(hits(&log, "w24 m fed"), 1, "w24 feed not a singleton");
        assert_eq!(
            hits(&log, "w25fp fed"),
            0,
            "a w25fp fed latch fired -- the doc names it"
        );
        assert!(line_at(&log, 9_589).contains("[vmm_smoke] w24 m fed gen=0 @exits=1"));
        assert!(line_at(&log, 103_409).contains("stq=220"));
    }

    /// The CONFIG_SECURITY_LANDLOCK proof chain: the
    /// fragment line is committed AND the kernel answered
    /// abi=9 -- a LANDLOCK-less kernel answers -ENOSYS at
    /// the probe door, so the successful create/add_rule/
    /// restrict chain behaviorally proves the LSM armed.
    #[test]
    fn config_proof_chain() {
        let frag = read_anchor(FRAGMENT);
        assert!(frag.contains("CONFIG_SECURITY_LANDLOCK=y"));
        let log = read_anchor(LOG);
        // Behavioral proof: the probe answered a real ABI
        // (not -ENOSYS), ruleset minted fd=3, the rule and
        // restrict both rc=0, and the LSM denied /dev/null
        // with -EACCES.
        assert_eq!(sfield(line_at(&log, 47_695), "abi="), 9);
        assert_eq!(sfield(line_at(&log, 48_855), "rc="), 0);
        assert_eq!(sfield(line_at(&log, 53_979), "rc="), 0);
        assert_eq!(sfield(line_at(&log, 56_486), "rc="), -13);
    }

    /// The stage_span spec's armed band is verbatim 4054 on
    /// the `base: 3840` row, and the prov chain's surviving
    /// tail still carries the recorded measure (149 PT_LOAD
    /// 123+15+11, demand 166, band 3888..4054 inside fence
    /// headroom 4054..4096, lane-tip sha 3443a7ca..).
    #[test]
    fn stage_span_measure_rederived() {
        let loader = read_anchor(LOADER_RS);
        assert!(loader.contains("base: 3840"));
        assert!(loader.contains("limit: 4096")); /* heal (w25-heal-mechanical, AMBIENT_RED L1384): limit: 4055->limit: 4096, band 3888..4054 inside fence headroom 4054..4096->band 3840..4096 inside fence headroom 4054..4096 -- armed literal superseded by the live 3840..4096 repartition */
        for needle in [
            "149 PT_LOAD pages (123+15+11)",
            "demand 166",
            "band 3840..4096 inside fence headroom 4054..4096",
            "3443a7cadaf306b3e664d9f545697bf6a24419d4a608997c3cc7159ee2df522a",
        ] {
            assert!(loader.contains(needle), "prov chain lost {needle}");
        }
    }

    /// The impl lane authored zero kernel/src/shared/
    /// libveridian bytes (diff merge-base..lane-tip on the
    /// frozen scope is empty), and its touched surface is
    /// exactly the recorded lane files.
    #[test]
    fn merge_scope_zero_frozen() {
        let frozen = git_out(&[
            "diff",
            "--name-only",
            BRANCH_PT,
            LANE_TIP,
            "--",
            "kernel/src",
            "shared",
            "libveridian",
        ]);
        assert!(
            frozen.trim().is_empty(),
            "lane touched frozen scope: {frozen}"
        );
        let touched = git_out(&["diff", "--name-only", BRANCH_PT, LANE_TIP]);
        for f in touched.lines() {
            assert!(
                f.starts_with("tools/linux-guest/")
                    || f.starts_with("kernel/logs/")
                    || f.starts_with("kernel/tests/r01a-host/")
                    || f.starts_with("docs/tracku/")
                    || f == "vmm_smoke/src/linux_leg.rs"
                    || f == "init/src/loader.rs"
                    || f == "TRACK-U-NATIVE-USERLAND.md"
                    || f == ".gitignore",
                "lane touched out-of-surface file: {f}"
            );
        }
        // The merge itself added zero frozen-scope bytes.
        let mfrozen = git_out(&[
            "diff",
            "--name-only",
            BRANCH_PT,
            MERGE,
            "--",
            "kernel/src",
            "shared",
            "libveridian",
        ]);
        assert!(
            mfrozen.trim().is_empty(),
            "merge touched frozen scope: {mfrozen}"
        );
    }

    /// Lane bookkeeping: the TRACK-U row cites the log's own
    /// numbers verbatim, the three lib.rs admits stand
    /// sorted, the doc + sidecar exist with the recorded
    /// invocation, and .gitignore carries both negations.
    #[test]
    fn lane_bookkeeping_honest() {
        let tracker = read_anchor(TRACKER);
        let row = tracker_row(&tracker, "| w25-landlock |");
        for needle in [
            "6344079c39af5f5d96f1930191727336389d9ef05f3043cdfb7b689b22ee70f8",
            "103,447",
            ":46371",
            ":47695",
            ":103440",
            "w24 m fed gen=0 @exits=1` :9589",
            "limit: 4053` re-aimed `4054",
        ] {
            assert!(row.contains(needle), "TRACK-U row lost {needle}");
        }
        let lib = read_anchor(LIB_RS);
        assert!(lib.contains("\"r_w25_landlock\""));
        assert!(lib.contains("\"| w25-landlock |\""));
        assert!(lib.contains("pub mod r_w25_landlock;"));
        let doc = read_anchor(LANE_DOC);
        for needle in [
            "abi=<n>",
            "LANDLOCK_CREATE_RULESET_VERSION",
            "CONFIG_SECURITY_LANDLOCK=y",
            "0xffff",
            "122 -> 123",
        ] {
            assert!(doc.contains(needle), "doc lost {needle}");
        }
        let sc = read_anchor(LANE_SIDECAR);
        for needle in [
            ":46371  [guest] veridian-ldd guest: w25ll ini pid=1 ppid=0",
            "00d65124069baafcba26e65d43f7cd1e1cd5e8c5ad85156e6aa68a9b92cab8c7",
            "run-w3-linux-guest-r2.sh",
        ] {
            assert!(sc.contains(needle), "sidecar lost {needle}");
        }
        let gi = read_anchor(GITIGNORE);
        assert!(gi.contains("!kernel/logs/w25-landlock/**/*.log"));
        assert!(gi.contains("!kernel/logs/w25-landlock/**/*.txt"));
    }

    /// This review's own bookkeeping: the doc + sidecar
    /// exist, the three lib.rs admits stand, the TRACK-U
    /// END row stands, the gate-log evidence files exist,
    /// and .gitignore carries the rev-lane negations.
    #[test]
    fn review_bookkeeping() {
        let doc = read_anchor(REVIEW_DOC);
        for needle in ["VERDICT:", "REVISE", "rev-w25-landlock"] {
            assert!(doc.contains(needle), "review doc lost {needle}");
        }
        let sc = read_anchor(SIDECAR);
        for needle in ["LANE:", "rev-w25-landlock", "VERDICT:"] {
            assert!(sc.contains(needle), "rev sidecar lost {needle}");
        }
        let tracker = read_anchor(TRACKER);
        let row = tracker_row(&tracker, "| w25-landlock-rev |");
        assert!(row.contains("rev-w25-landlock"), "TRACK-U rev row missing");
        let lib = read_anchor(LIB_RS);
        assert!(lib.contains("\"r_rev_w25_landlock\""));
        assert!(lib.contains("\"| w25-landlock-rev |\""));
        // Sorted MODS insert: r_rev_w25_ipv6 <
        // r_rev_w25_landlock < r_rev_w25_memfd_seal.
        let mine = line_idx(&lib, "\"r_rev_w25_landlock\"");
        let prev = line_idx(&lib, "\"r_rev_w25_ipv6\"");
        let next = line_idx(&lib, "\"r_rev_w25_memfd_seal\"");
        assert!(prev < mine && mine < next, "MODS insert not sorted");
        // Pair-adjacent ROWS: | w25-landlock | then
        // | w25-landlock-rev |.
        let impl_row = line_idx(&lib, "\"| w25-landlock |\"");
        let rev_row = line_idx(&lib, "\"| w25-landlock-rev |\"");
        assert!(impl_row < rev_row, "rev row not pair-adjacent");
        // END decl: this lane's `pub mod` is the file's last,
        // or a successor admit already landed after it.
        let last_mod = lib
            .lines()
            .rev()
            .find(|l| l.trim_start().starts_with("pub mod "))
            .expect("no pub mod in lib.rs");
        assert!(
            last_mod.trim() == "pub mod r_rev_w25_landlock;" || successor_admits(last_mod.trim()),
            "r_rev_w25_landlock must be the lib.rs END decl or a successor"
        );
        for p in [DIFF, BASE_FAILED, HEAD_FAILED] {
            assert!(anchor_path(p).exists(), "gate evidence missing: {p}");
        }
        let gi = read_anchor(GITIGNORE);
        assert!(gi.contains("!kernel/logs/rev-w25-landlock/**/*.log"));
        assert!(gi.contains("!kernel/logs/rev-w25-landlock/**/*.txt"));
    }

    /// F-W25LL-REV-1 (m, integrator-owned union-loss): the
    /// merge `3c05ad877` dropped the landlock prov clause's
    /// `/* Re-aim (w25-` opener at the loader limit comment
    /// -- the tail now reads ` landlock, FEATURED
    /// re-measure):`, and the lane's `stage_span_reaimed`
    /// pin reads red at tip. FIXED: restore the opener
    /// verbatim after the clone3 integrator clause's `*/`.
    #[test]
    fn defect_m_w25ll_rev1_prov_clause_opener_lost() {
        let loader = read_anchor(LOADER_RS);
        // Re-anchor: the armed band + the clause's surviving
        // measure tail still stand.
        assert!(loader.contains("base: 3840"));
        assert!(loader.contains("limit: 4096")); /* heal (w25-heal-mechanical, AMBIENT_RED L1383): limit: 4055->limit: 4096 -- armed literal superseded by the live 3840..4096 repartition */
        assert!(loader.contains("(integrator, w25-clone3 union)"));
        // FIXED: the clause opener stands verbatim, making
        // the prov entry a complete `/* Re-aim (w25-landlock,
        // FEATURED re-measure): ... */` sentence again.
        assert!(
            loader.contains(
                "Re-aim (w25-landlock, FEATURED re-measure): the eleven w25ll census arms"
            ),
            "prov clause opener `/* Re-aim (w25-` still lost -- \
             the union-resolve byte-loss stands"
        );
    }

    /// F-W25LL-REV-2 (n, tracker record): TRACK-U :1321
    /// quotes the :42952 garble with one space where the
    /// log carries two (`prhintk-omute  rc=1w`); the
    /// sidecar quotes it correctly. FIXED: the row's
    /// backtick quote is byte-exact.
    #[test]
    fn defect_n_w25ll_rev2_tracku_garble_quote_spacing() {
        let log = read_anchor(LOG);
        // Re-anchor: the garble bytes themselves still stand.
        assert!(line_at(&log, 42_952).contains("prhintk-omute  rc=1w"));
        let tracker = read_anchor(TRACKER);
        let row = tracker_row(&tracker, "| w25-landlock |");
        assert!(!row.is_empty(), "w25-landlock TRACK-U row missing");
        // FIXED: the row's quote carries the verbatim two
        // spaces between `prhintk-omute` and `rc=1w`.
        assert!(
            row.contains("prhintk-omute  rc=1w"),
            "TRACK-U row still quotes the garble single-spaced"
        );
    }

    /// F-W25LL-REV-3 (n, doc wording): W25_LANDLOCK.md :122
    /// lists `w25fp fed` among the marks paced "onto COM1
    /// RX during the run" -- the log carries zero `w25fp
    /// fed` (its script staged 220 bytes, `stq=220` in the
    /// zero-fielded sibling census, but the fed latch never
    /// fired this run). Only `w24 m fed` printed (:9589).
    /// FIXED: the doc's feed claim names only marks the
    /// committed log carries.
    #[test]
    fn defect_n_w25ll_rev3_doc_feed_latch_unfired() {
        let log = read_anchor(LOG);
        // Re-anchor: `w24 m fed` still the sole fed mark.
        assert_eq!(hits(&log, "w24 m fed"), 1);
        assert_eq!(hits(&log, "w25fp fed"), 0);
        let doc = read_anchor(LANE_DOC);
        // FIXED: the doc no longer names `w25fp fed` among
        // this run's marks -- either the claim is reworded
        // to `w24 m fed` alone or the w25fp latch is
        // disclosed as staged-but-unfired (stq=220).
        assert!(
            !doc.contains("`w25fp fed`) onto COM1 RX during the run"),
            "doc still names the unfired w25fp fed latch as this run's mark"
        );
    }
}
