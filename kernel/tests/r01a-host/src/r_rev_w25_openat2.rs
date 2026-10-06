//! rev-w25-openat2 -- hostile independent review of the
//! merged w25-openat2 impl lane (merge `e0c18f769` onto
//! `wave1/integration`, parents `3c05ad877` the
//! w25-landlock merge and `02d2c7b54` the lane tip; lane
//! branched off `691901722`).
//!
//! Every claim re-derived from committed bytes, never
//! trusted: the carrier log's census marks verbatim at
//! their recorded offsets (ini/set/oa2/bas/nsl/xdv/irt/
//! nml/inv/all = 1, bnd = 0, census :89273), the openat2
//! semantics re-checked against x86_64 uapi (open_how
//! {flags, mode, resolve} 24B + nr 437; NO_SYMLINKS ->
//! -ELOOP on the real chain; NO_XDEV rootfs->devtmpfs ->
//! -EXDEV; IN_ROOT clamps "../../inner.txt" at /jail ->
//! the "I" byte while resolve=0 escapes to /inner.txt ->
//! -ENOENT; NO_MAGICLINKS on /proc/self/fd/<kfd> ->
//! -ELOOP; resolve bit 0x40 -> -EINVAL; usize 40 dirty
//! tail -> -E2BIG), the fixtures the persona builds
//! (mkdir /jail, /o2real.txt "O2", /jail/inner.txt "I",
//! the /o2l2 -> /o2l1 -> /o2real.txt chain -- all rc'd
//! in `set`), the honest bound (`bnd` = 0, zero
//! -ENOSYS/-EPERM, zero `w25o2 bnd`/`w25o2 fail` marks),
//! the census machinery (11 counters x2 arm sites,
//! trailing-space needles so `w25o2 fail <stage>` can
//! never alias -- the fail token precedes the stage tag),
//! merge scope (zero kernel/src/shared/libveridian bytes;
//! init touched only at loader.rs's provenance line), and
//! the negative space (zero `w25o2 fail`, zero real
//! panic/BUG/Oops in the carrier -- the three `grep -c`
//! hits are "[TIMER DEBUG]" substring false-positives).
//!
//! One `defect_*` pin asserts the corrected state and
//! stays expected-red until the integrator heal lands:
//!
//! - `defect_C_w25o2_rev1_stage_span_band` (C,
//!   integrator-owned): the merged tip's FEATURED union
//!   ELF re-measured by this review (agent.ld-linked,
//!   `--features w22-virtio-console`, readelf per-segment
//!   page-span + 16 stack + DDENV) is 150 PT_LOAD pages
//!   (124+15+11) = demand 167 > the committed band
//!   3888..4054 (166 slots) -- the loader's own check
//!   (`stage_span.base + demand > limit` at
//!   init/src/loader.rs:4074-4083) prints "staging
//!   demand 167 exceeds declared span 3888..4054;
//!   denied" and vmm_smoke never spawns: as committed
//!   the carrier cannot launch on this tree. Both
//!   parents measured honestly and this review
//!   reproduces both: the landlock merge tip
//!   `3c05ad877` rebuilds to 149 PT_LOAD (123+15+11)
//!   demand 166 fitting the band; the lane tip
//!   `02d2c7b54` rebuilds BYTE-EXACT to its recorded
//!   sha256 `88ec1300aef936f661259dabd25ea1d6ababd1
//!   c2b50fe4633d4431cded231c12` (149/166) -- the
//!   union then grew the first LOAD one page
//!   (123 -> 124) and nobody re-measured at merge.
//!   F-W25SD-REV-1 / F-W25V6-REV-1 / F-W25FN-REV-2
//!   class. FIXED: `limit: >= 4055` (3888..4055 = 167
//!   slots, inside fence headroom ..4096) and the prov
//!   chain records the real union numbers (150
//!   PT_LOAD = 124+15+11, demand 167).
//!
//! Green pins: the lane's own claims all re-derive TRUE
//! -- the finding is merge-window union supersession,
//! not lane-authored error.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use std::process::Command;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_rev_w25_openat2.rs";
    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const INIT_C: &str = "tools/linux-guest/src/w25-openat2-init.c";
    const UART_H: &str = "tools/linux-guest/src/w25-openat2-uart.h";
    const PACK_SH: &str = "tools/linux-guest/pack-w25-openat2-initramfs.sh";
    const LOADER_RS: &str = "init/src/loader.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const LANE_DOC: &str = "docs/tracku/W25_OPENAT2.md";
    const LANE_SIDECAR: &str = "kernel/logs/solo-integration/w25-openat2.cmd.txt";
    const IMPL_PIN: &str = "kernel/tests/r01a-host/src/r_w25_openat2.rs";
    const REVIEW_DOC: &str = "docs/tracku/reviews/w25-openat2.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/rev-w25-openat2.cmd.txt";
    const GITIGNORE: &str = ".gitignore";
    const LOG: &str = "kernel/logs/w25-openat2/carrier-release.host-smp1-m768.log";
    const LOG_CMD: &str = "kernel/logs/w25-openat2/carrier-release.host-smp1-m768.cmd.txt";
    const EVIDENCE: &str = "kernel/logs/rev-w25-openat2/evidence-slices.log";
    const SOURCE_AUDIT: &str = "kernel/logs/rev-w25-openat2/source-audit.log";
    const SUITE_COMM: &str = "kernel/logs/rev-w25-openat2/suite-comm.txt";

    /// The merge under review (wave1/integration tip at
    /// branch cut).
    const MERGE: &str = "e0c18f769";
    /// The lane-side parent (feat/w25-openat2 tip).
    const LANE: &str = "02d2c7b54";
    /// The integration-side parent (the w25-landlock
    /// merge).
    const PARENT: &str = "3c05ad877";

    /// 0-based line index of `needle`'s first hit in `src`.
    fn line_idx(src: &str, needle: &str) -> usize {
        src.lines()
            .position(|l| l.contains(needle))
            .unwrap_or_else(|| panic!("needle missing: {needle}"))
    }

    /// The 1-based-numbered line of `src` (the carrier's
    /// own numbering).
    fn line_at<'a>(src: &'a str, n: usize) -> &'a str {
        src.lines()
            .nth(n - 1)
            .unwrap_or_else(|| panic!("line {n} missing"))
    }

    /// Lines between `# head-only` and `# base-only`
    /// markers in a suite-comm diff file.
    fn headonly(comm: &str) -> Vec<String> {
        let mut out = Vec::new();
        let mut inside = false;
        for l in comm.lines() {
            if l.starts_with("# head-only") {
                inside = true;
                continue;
            }
            if l.starts_with("# base-only") {
                break;
            }
            if inside && !l.trim().is_empty() {
                out.push(l.trim().to_string());
            }
        }
        out
    }

    /// sha256sum of a repo-root-relative file.
    fn sha256_of(path: &str) -> String {
        let out = Command::new("sha256sum")
            .arg(repo_root().join(path))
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

    /// The live `limit: <N>` literal on the vmm_smoke
    /// stage_span spec (the `base: 3888` spec's own row) --
    /// extracted, never quoted, so the semantic obligation
    /// survives any later union re-aim.
    fn live_stage_span_limit(loader: &str) -> u64 {
        let base = line_idx(loader, "base: 3888");
        loader
            .lines()
            .skip(base)
            .take(4)
            .filter_map(|l| {
                l.trim_start()
                    .strip_prefix("limit: ")
                    .and_then(|rest| rest.split(',').next())
                    .and_then(|n| n.trim().parse::<u64>().ok())
            })
            .next()
            .expect("no limit row after base: 3888")
    }

    /// `path` holds only US-ASCII bytes.
    fn assert_ascii(path: &str) {
        let bytes = std::fs::read(repo_root().join(path)).unwrap_or_else(|e| panic!("{path}: {e}"));
        let bad = bytes.iter().filter(|b| !b.is_ascii()).count();
        assert_eq!(bad, 0, "{path} carries {bad} non-ASCII bytes");
    }

    /// The w25o2 census stage tags in wire order.
    const STAGES: [&str; 11] = [
        "ini", "set", "oa2", "bas", "nsl", "xdv", "irt", "nml", "inv", "bnd", "all",
    ];

    // --- A. green re-derivation pins: every substantive
    //        claim recomputed from the committed bytes,
    //        never trusted.

    /// Carrier identity + clean run: sha256, line count,
    /// teardown tail, the runner record's own claims.
    #[test]
    fn carrier_identity_verbatim() {
        assert_eq!(
            sha256_of(LOG),
            "add35d28adbfe480b1e9af99b9d94c4923b6a77fb925c2a1a94d5edc843f7b09"
        );
        let log = read_anchor(LOG);
        assert_eq!(log.lines().count(), 89_281, "carrier line count drifted");
        assert_eq!(
            line_at(&log, 89_281),
            "[vmm_smoke] exiting; teardown via SYS_PROCESS_EXIT"
        );
        let cmd = read_anchor(LOG_CMD);
        for needle in [
            "iter1_terminal_marker=observed",
            "iter1_log_sha256=add35d28adbfe480b1e9af99b9d94c4923b6a77fb925c2a1a94d5edc843f7b09",
            "marker_misses=0",
            "exit_status=0",
            "smp=1",
            "memory_mib=768",
            "timeout_s=3600",
            "mode=linux-guest-carrier",
        ] {
            assert!(cmd.contains(needle), "runner record missing {needle}");
        }
        // The carrier carried no fault: zero real
        // panic/BUG/Oops lines. ("[TIMER DEBUG]" lines
        // contain "BUG" as a substring -- the word-bounded
        // count is what matters.)
        for pat in ["panic", "Oops", "BUG:", "BUG at", "vec=0xd"] {
            assert_eq!(
                log.matches(pat).count(),
                0,
                "carrier carries a real fault line containing {pat}"
            );
        }
    }

    /// Every counted mark verbatim at its recorded offset,
    /// in wire order, singleton, field-exact -- and the
    /// census line carries all eleven fields in order.
    #[test]
    fn census_marks_verbatim_at_offsets() {
        let log = read_anchor(LOG);
        let marks: [(usize, &str); 11] = [
            (32_954, "w25o2 ini pid=1 ppid=0"),
            (34_496, "w25o2 set mk=0 f1=3 w1=2 f2=3 w2=1 l1=0 l2=0 ok=1"),
            (35_378, "w25o2 oa2 rc=3 ok=1"),
            (36_435, "w25o2 bas fd=3 n=2 m=1 ok=1"),
            (37_361, "w25o2 nsl rc=-40 ok=1"),
            (38_397, "w25o2 xdv rc=-18 r0=4 ok=1"),
            (39_873, "w25o2 irt jfd=4 fd=5 n=1 b=00000049 r0=-2 ok=1"),
            (40_909, "w25o2 nml rc=-40 r0=4 ok=1"),
            (41_966, "w25o2 inv r1=-22 r2=-7 ok=1"),
            (
                89_273,
                "w25o2 done: ini=1 set=1 oa2=1 bas=1 nsl=1 xdv=1 irt=1 nml=1 inv=1 bnd=0 all=1",
            ),
            (
                43_795,
                "w25o2 all set=1 oa2=1 bas=1 nsl=1 xdv=1 irt=1 nml=1 inv=1 ok=1",
            ),
        ];
        // Each mark byte-exact at its recorded line.
        for (n, needle) in marks {
            let l = line_at(&log, n);
            assert!(
                l.contains(needle),
                "carrier :{n} does not carry `{needle}` verbatim: {l}"
            );
        }
        // Every stage needle is a singleton on the wire.
        for s in STAGES {
            if s == "bnd" {
                continue; // bnd never fired: zero marks, not one.
            }
            let needle = format!("w25o2 {s} ");
            assert_eq!(
                log.matches(&needle).count(),
                1,
                "w25o2 {s} mark not a singleton on the wire"
            );
        }
        // Wire order: each stage strictly after the prior.
        let order = [
            "w25o2 ini ",
            "w25o2 set ",
            "w25o2 oa2 ",
            "w25o2 bas ",
            "w25o2 nsl ",
            "w25o2 xdv ",
            "w25o2 irt ",
            "w25o2 nml ",
            "w25o2 inv ",
            "w25o2 all ",
            "w25o2 done:",
        ];
        let mut prev = 0usize;
        for needle in order {
            let p = log
                .find(needle)
                .unwrap_or_else(|| panic!("{needle} absent"));
            assert!(p > prev, "wire order broken at {needle}");
            prev = p;
        }
        // The hush prefix marks (uncounted w25oz) precede
        // the first counted mark -- printk-mute happened
        // before ini, exactly as disclosed.
        for hush in ["w25oz"] {
            let p = log.find(hush).expect("w25oz hush absent");
            assert!(
                p < log.find("w25o2 ini ").unwrap(),
                "hush mark after ini -- single-writer wire order broken"
            );
        }
        // The census follows w25pf's own census on this
        // wire (the persona family's chronological append).
        let pf = log.find("w25pf done:").expect("w25pf census absent");
        let o2 = log.find("w25o2 done:").unwrap();
        assert!(pf < o2, "w25o2 census does not follow w25pf's");
    }

    /// The openat2 semantics: the persona's constants are
    /// the x86_64 uapi's and every recorded errno/byte is
    /// the kernel's real verdict.
    #[test]
    fn openat2_semantics_rederived() {
        let h = read_anchor(UART_H);
        for needle in [
            "437", // __NR_openat2 x86_64
            "83",  // __NR_mkdir
            "88",  // __NR_symlink
            "W25_RESOLVE_NO_XDEV",
            "W25_RESOLVE_NO_MAGICLINKS",
            "W25_RESOLVE_NO_SYMLINKS",
            "W25_RESOLVE_BENEATH",
            "W25_RESOLVE_IN_ROOT",
            "W25_RESOLVE_CACHED",
            "struct w25_open_how",
            "flags",
            "mode",
            "resolve",
        ] {
            assert!(h.contains(needle), "uart.h missing {needle}");
        }
        // The errno table the persona encodes -- each
        // W25_E<name> define carries the x86_64 value.
        for (name, val) in [
            ("EPERM", "1"),
            ("ENOENT", "2"),
            ("E2BIG", "7"),
            ("EXDEV", "18"),
            ("EINVAL", "22"),
            ("ENOSYS", "38"),
            ("ELOOP", "40"),
        ] {
            assert!(
                h.lines()
                    .any(|l| l.contains(&format!("W25_{name}")) && l.trim_end().ends_with(val)),
                "uart.h errno W25_{name} != {val}"
            );
        }
        let c = read_anchor(INIT_C);
        // open_how fields populated + the resolve mask set.
        for needle in [
            "w25_openat2",
            "how.resolve",
            "W25_RESOLVE_NO_SYMLINKS",
            "W25_RESOLVE_NO_XDEV",
            "W25_RESOLVE_IN_ROOT",
            "W25_RESOLVE_NO_MAGICLINKS",
            "0x40",
        ] {
            assert!(c.contains(needle), "persona missing {needle}");
        }
        // The log's own errno/byte evidence.
        let log = read_anchor(LOG);
        for needle in [
            "w25o2 nsl rc=-40 ok=1",               // NO_SYMLINKS -> -ELOOP
            "w25o2 xdv rc=-18 r0=4 ok=1",          // NO_XDEV -> -EXDEV vs mint
            "w25o2 irt jfd=4 fd=5 n=1 b=00000049", // IN_ROOT -> 'I' (0x49)
            "w25o2 nml rc=-40 r0=4 ok=1",          // NO_MAGICLINKS -> -ELOOP
            "w25o2 inv r1=-22 r2=-7 ok=1",         // -EINVAL + -E2BIG
        ] {
            assert!(log.contains(needle), "log missing semantics {needle}");
        }
    }

    /// The persona really builds the fixtures and each
    /// resolve probe hits the fixture it claims.
    #[test]
    fn fixtures_persona_built() {
        let c = read_anchor(INIT_C);
        for needle in [
            "\"/jail\"",
            "\"/o2real.txt\"",
            "\"/jail/inner.txt\"",
            "\"/o2l1\"",
            "\"/o2l2\"",
            "w25_mkdir",
            "w25_symlink",
            "O_WRONLY",
            "O_CREAT",
            "O_TRUNC",
            "O_DIRECTORY",
            "\"../../inner.txt\"",
            "\"/dev/null\"",
            "\"/proc/self/fd/\"",
        ] {
            assert!(c.contains(needle), "persona fixture missing {needle}");
        }
        // The `set` mark proves the fixture builds all
        // returned their expected rcs, on the wire.
        let log = read_anchor(LOG);
        assert!(log.contains("w25o2 set mk=0 f1=3 w1=2 f2=3 w2=1 l1=0 l2=0 ok=1"));
        // The mount legs the xdv/nml probes depend on are
        // hushed but rc'd (devtmpfs + proc under w25oz).
        assert!(
            c.contains("devtmpfs") && c.contains("proc"),
            "mounts absent"
        );
    }

    /// The honest bound stayed 0: no `w25o2 bnd` mark, no
    /// `w25o2 fail` mark, every stage's ok=1 on the wire.
    #[test]
    fn honest_bound_zero() {
        let log = read_anchor(LOG);
        assert_eq!(log.matches("w25o2 bnd ").count(), 0, "bound mark fired");
        assert_eq!(log.matches("w25o2 fail").count(), 0, "abort mark fired");
        assert!(
            log.contains(
                "w25o2 done: ini=1 set=1 oa2=1 bas=1 nsl=1 xdv=1 irt=1 nml=1 inv=1 bnd=0 all=1"
            ),
            "census line not field-exact (bnd=0 inside the done row)"
        );
        // No mark carries a bound-path errno field.
        for l in log.lines().filter(|l| l.contains("w25o2 ")) {
            assert!(!l.contains("=-38"), "ENOSYS surfaced: {l}");
            assert!(!l.contains("=-1 "), "EPERM surfaced: {l}");
        }
    }

    /// The census machinery the merge unioned: eleven
    /// decls, eleven arms at BOTH sites (THR-line +
    /// tail-flush), trailing-space needles, and the done
    /// print strictly after w25pf's -- all intact on the
    /// merged tip.
    #[test]
    fn census_machinery_intact() {
        let leg = read_anchor(LEG_RS);
        for s in STAGES {
            assert!(
                leg.contains(&format!("let mut w25o2_{s} = 0u64;")),
                "w25o2_{s} counter decl missing"
            );
            let arm = format!("w25o2_{s} += 1;");
            assert_eq!(
                leg.matches(&arm).count(),
                2,
                "w25o2_{s} arm count != 2 (THR + tail-flush)"
            );
            let needle = format!("w25o2 {s} \"");
            assert_eq!(
                leg.matches(&needle).count(),
                2,
                "w25o2 {s} trailing-space needle count != 2"
            );
        }
        // The census print keeps all eleven labels in
        // order plus the closing newline.
        let c = line_idx(&leg, "w25o2 done: ini=");
        let window: String = leg.lines().skip(c).take(30).collect();
        for lab in [
            "print(\" set=\");",
            "print(\" oa2=\");",
            "print(\" bas=\");",
            "print(\" nsl=\");",
            "print(\" xdv=\");",
            "print(\" irt=\");",
            "print(\" nml=\");",
            "print(\" inv=\");",
            "print(\" bnd=\");",
            "print(\" all=\");",
            "print(\"\\n\");",
        ] {
            assert!(window.contains(lab), "census print missing {lab}");
        }
        // The print block sits strictly after w25pf's.
        let pf = line_idx(&leg, "w25pf done:");
        assert!(pf < c, "w25o2 census print not after w25pf's");
    }

    /// The stage_span prov chain: the openat2 clause sits
    /// verbatim AFTER the landlock clause; the lane's own
    /// recorded measure (149 PT_LOAD = 123+15+11, demand
    /// 166, sha 88ec1300...) is preserved verbatim in the
    /// appended clause, and the clause itself was authored
    /// on the lane tip -- P1 never carried it. The armed
    /// literal is read live by the defect pin.
    #[test]
    fn stage_span_prov_chain_honest() {
        let loader = read_anchor(LOADER_RS);
        let landlock = loader
            .find("landlock, FEATURED re-measure")
            .expect("landlock clause absent");
        let openat2 = loader
            .find("Re-aim (w25-openat2, FEATURED re-measure)")
            .expect("openat2 clause absent");
        assert!(landlock < openat2, "openat2 clause not after landlock");
        for needle in [
            "149 PT_LOAD",
            "123+15+11",
            "demand 166",
            "limit 4053 -> 4054",
            "88ec1300aef936f661259dabd25ea1d6ababd1c2b50fe4633d4431cded231c12",
            "band 3888..4054",
        ] {
            assert!(loader.contains(needle), "prov chain missing {needle}");
        }
        // The clause is the lane's own-tip record, not a
        // merge-time invention: present at LANE, absent
        // at PARENT.
        let lane_loader = git_out(&["show", &format!("{LANE}:init/src/loader.rs")]);
        assert!(lane_loader.contains("Re-aim (w25-openat2, FEATURED re-measure)"));
        assert!(lane_loader.contains("limit: 4054"));
        let parent_loader = git_out(&["show", &format!("{PARENT}:init/src/loader.rs")]);
        assert!(!parent_loader.contains("Re-aim (w25-openat2"));
        // The lane measured its own tip honestly -- the
        // recorded sha256 reproduces byte-exact on the
        // lane tree (rebuilt this session: 149 PT_LOAD
        // 123+15+11, demand 166, sha 88ec1300...). The
        // prov record stays verbatim post-heal.
    }

    /// Merge scope: the merge window authored zero
    /// kernel/src/shared/libveridian/pm/tools bytes and
    /// touched init only at loader.rs.
    #[test]
    fn merge_scope_zero_production() {
        let diff = git_out(&["diff", "--name-only", &format!("{MERGE}^1"), MERGE]);
        for p in diff.lines() {
            assert!(
                !p.starts_with("kernel/src")
                    && !p.starts_with("shared/")
                    && !p.starts_with("libveridian")
                    && !p.starts_with("pm/")
                    && !(p.starts_with("init/") && p != "init/src/loader.rs"),
                "production byte authored by merge window: {p}"
            );
        }
    }

    /// The lane doc carries the mechanism record it
    /// claims: the verbatim wire block, the census
    /// ordering, the stage_span paragraph, the hush
    /// disclosure.
    #[test]
    fn docs_hold_mechanism() {
        let doc = read_anchor(LANE_DOC);
        for needle in [
            "w25o2 ini",
            "w25o2 done:",
            "w25pf done:",
            "RESOLVE_NO_SYMLINKS",
            "RESOLVE_NO_XDEV",
            "RESOLVE_IN_ROOT",
            "RESOLVE_NO_MAGICLINKS",
            "stage_span",
            "123+15+11",
            "demand 166",
            "88ec1300",
            "w25oz",
            "-ELOOP",
            "-EXDEV",
            "-E2BIG",
        ] {
            assert!(doc.contains(needle), "lane doc missing {needle}");
        }
        // The TRACK-U row carries the verbatim mark
        // offsets + census + sha.
        let t = read_anchor(TRACKER);
        let row = t
            .lines()
            .find(|l| l.starts_with("| w25-openat2 |"))
            .expect("TRACK-U impl row missing");
        for needle in [
            ":32954",
            ":34496",
            ":35378",
            ":36435",
            ":37361",
            ":38397",
            ":39873",
            ":40909",
            ":41966",
            ":43795",
            ":89273",
            ":89281",
            "add35d28adbfe480b1e9af99b9d94c4923b6a77fb925c2a1a94d5edc843f7b09",
            "89,281",
            "bnd=0",
        ] {
            assert!(row.contains(needle), "TRACK-U row missing {needle}");
        }
    }

    /// The lane sidecar carries its own invocation and
    /// the persona/pack byte-exact shas (rebuilt this
    /// session: init sha `294593ae...73f4`, cpio sha
    /// `2dbd9aec...460e` reproduce verbatim).
    #[test]
    fn sidecar_holds_invocation() {
        let s = read_anchor(LANE_SIDECAR);
        for needle in [
            "w22-virtio-console",
            "linux-guest-carrier",
            "add35d28adbfe480b1e9af99b9d94c4923b6a77fb925c2a1a94d5edc843f7b09",
            "294593ae",
            "2dbd9aec",
            "691901722",
        ] {
            assert!(s.contains(needle), "lane sidecar missing {needle}");
        }
    }

    /// The impl lane's own admits all still stand: pin
    /// file exists, sorted MODS seat, pair-adjacent ROWS
    /// seat, END decl.
    #[test]
    fn lane_bookkeeping_intact() {
        assert!(anchor_path(IMPL_PIN).exists());
        let lib = read_anchor(LIB_RS);
        let pos = |n: &str| lib.find(n).unwrap_or_else(|| panic!("{n}"));
        assert!(
            pos("\"r_w25_mount_fs\"") < pos("\"r_w25_openat2\"")
                && pos("\"r_w25_openat2\"") < pos("\"r_w25_pidfd\""),
            "impl MODS seat broken"
        );
        assert!(
            pos("\"| w25-openat2 |\"") < pos("\"| w25-pidfd |\""),
            "impl ROWS seat broken"
        );
        assert!(lib.contains("pub mod r_w25_openat2;"));
    }

    // --- B. defect_* pin: asserts the FIXED state and
    //        stays expected-red until the integrator heal
    //        lands.

    /// F-W25O2-REV-1 (C, integrator-owned): the committed
    /// band `base: 3888, limit: 4054` is 166 slots but the
    /// merged-tip FEATURED union ELF re-measured by this
    /// review (agent.ld-linked, `--features
    /// w22-virtio-console`, readelf per-segment page-span
    /// + 16 stack + DDENV) is 150 PT_LOAD pages
    /// (124+15+11) = demand 167 -- under-provisioned by 1;
    /// the loader denies the spawn and the carrier can
    /// never launch on this tree. The lane's own-tip
    /// measure is honest (lane tip rebuilds to the
    /// recorded sha `88ec1300...` byte-exact at
    /// 149/123+15+11/166; landlock merge tip `3c05ad877`
    /// rebuilds 149/166 too) -- the union's first LOAD
    /// grew 123 -> 124 at merge and no re-measure landed.
    /// F-W25SD-REV-1 / F-W25V6-REV-1 / F-W25FN-REV-2
    /// class. FIXED: `limit: >= 4055` and the prov chain
    /// names the real union numbers.
    #[test]
    fn defect_C_w25o2_rev1_stage_span_band() {
        let loader = read_anchor(LOADER_RS);
        let limit = live_stage_span_limit(&loader);
        assert!(
            limit >= 4055,
            "stage_span band still under-covers the merged union \
             demand 167 (limit {limit} gives {} slots)",
            limit - 3888
        );
        // Prov entries are append-only: FIXED means a
        // later re-aim entry records the real union
        // numbers.
        assert!(
            loader.contains("150 PT_LOAD")
                && loader.contains("124+15+11")
                && loader.contains("demand 167"),
            "the merged-tip union numbers (150 PT_LOAD = 124+15+11 \
             = demand 167) remain unrecorded in the stage_span \
             provenance chain"
        );
    }

    // --- C. this lane's own records + bookkeeping.

    /// The review's own admits: TRACK-U `|
    /// w25-openat2-rev |` END row, MODS sorted seat
    /// (r_rev_w25_mount_fs < r_rev_w25_openat2 <
    /// r_rev_w25_posix_mq), ROWS pair-adjacent after the
    /// impl row, END decl appended, .gitignore pair,
    /// review doc + evidence + sidecar present, US-ASCII
    /// authored files.
    #[test]
    fn rev_bookkeeping() {
        let lib = read_anchor(LIB_RS);
        let pos = |n: &str| lib.find(n).unwrap_or_else(|| panic!("{n}"));
        assert!(
            pos("\"r_rev_w25_mount_fs\"") < pos("\"r_rev_w25_openat2\"")
                && pos("\"r_rev_w25_openat2\"") < pos("\"r_rev_w25_posix_mq\""),
            "rev MODS admit not at sorted position"
        );
        assert!(
            pos("\"| w25-openat2 |\"") < pos("\"| w25-openat2-rev |\"")
                && pos("\"| w25-openat2-rev |\"") < pos("\"| w25-pidfd |\""),
            "rev ROWS admit not pair-adjacent"
        );
        assert!(lib.contains("pub mod r_rev_w25_openat2;"));
        let tracker = read_anchor(TRACKER);
        assert!(tracker.contains("| w25-openat2-rev |"));
        let gi = read_anchor(GITIGNORE);
        for n in [
            "!kernel/logs/rev-w25-openat2/**/*.log",
            "!kernel/logs/rev-w25-openat2/**/*.txt",
        ] {
            assert!(gi.contains(n), "gitignore missing {n}");
        }
        for p in [REVIEW_DOC, SIDECAR, EVIDENCE, SOURCE_AUDIT, SELF_RS] {
            assert!(anchor_path(p).exists(), "missing {p}");
        }
        for p in [SELF_RS, REVIEW_DOC, SIDECAR] {
            assert_ascii(p);
        }
    }

    /// The review doc and sidecar exist and carry the
    /// verdict and the finding id.
    #[test]
    fn review_doc_holds_verdict() {
        let doc = read_anchor(REVIEW_DOC);
        for needle in [
            "REVISE",
            "1C",
            "F-W25O2-REV-1",
            "e0c18f769",
            "demand 167",
            "4055",
        ] {
            assert!(doc.contains(needle), "review doc missing {needle}");
        }
        let sidecar = read_anchor(SIDECAR);
        for needle in ["VERDICT:", "rev-w25-openat2"] {
            assert!(sidecar.contains(needle), "sidecar missing {needle}");
        }
    }

    /// The paired-suite record is honest: head-only reds
    /// are this review's defect pin plus the ambient
    /// committed-delta scope/record family (n-AM24-5 /
    /// m-AM39-4 class -- corr_scope_* / audit defect-state
    /// pins that go red on the next lane's arrival by
    /// design; the healing pass is the successor's) plus
    /// `r_rev_w16_unsafe_docs::bookkeeping`, the documented
    /// foreign-lane scope guard that trips on any file a
    /// review branch adds (rev-w25-timerfd precedent:
    /// "expected-red class for review branches; disclosed,
    /// not chased"). Zero base-only (nothing healed), and
    /// none of the impl's own pins appear in the FAILED set.
    #[test]
    fn suite_second_pass_honest() {
        let comm = read_anchor(SUITE_COMM);
        assert!(!comm.trim().is_empty(), "suite-comm empty");
        let head = headonly(&comm);
        for n in &head {
            let name = n.as_str();
            assert!(
                name.contains("r_rev_w25_openat2::tests::defect_")
                    || name.contains("corr_scope")
                    || name.contains("corr_")
                    || name.contains("audit")
                    || name.contains("scope")
                    || name == "r_rev_w16_unsafe_docs::tests::bookkeeping",
                "unclassified head-only red: {name}"
            );
        }
        assert!(
            head.iter().any(|n| n.contains("defect_C_w25o2_rev1")),
            "this review's defect pin missing from the head-only set"
        );
        assert!(
            !head.iter().any(|n| n.contains("r_w25_openat2")),
            "impl pin unexpectedly red"
        );
        // Zero base-only (nothing healed on head).
        let base: Vec<&str> = comm
            .lines()
            .skip_while(|l| !l.starts_with("# base-only"))
            .skip(1)
            .filter(|l| !l.trim().is_empty())
            .collect();
        assert!(base.is_empty(), "base-only reds present: {base:?}");
    }
}
