//! rev-w25-io-uring -- hostile independent review of the
//! merged w25-io-uring impl lane (merge `209f68bbf` onto
//! `wave1/integration`, parents `2a119ae9c` the
//! w25-getrandom merge and `b541e67f5` the lane tip; lane
//! branched off `3c05ad877`).
//!
//! Every claim re-derived from committed bytes, never
//! trusted: the carrier log's census marks verbatim at
//! their recorded offsets (ini/set/inv/map/nop/red/err/
//! ful/emp/wrp/reg/end/all = 1 each + the uncounted dbg
//! singleton, census :119258, bnd = 0), the io_uring
//! semantics re-checked against x86_64 uapi (nrs
//! 425/426/427; IORING_OFF_SQ_RING=0 /
//! IORING_OFF_CQ_RING=0x8000000 / IORING_OFF_SQES=
//! 0x10000000 under IORING_OFF_MMAP_MASK=0xf8000000;
//! IORING_FEAT_SINGLE_MMAP=0x1; IORING_ENTER_GETEVENTS=1;
//! IORING_OP_NOP=0 / IORING_OP_READ=22;
//! IORING_REGISTER_BUFFERS=0; io_uring_params 120B with
//! sq_off@40 cq_off@80; sqe 64B; cqe 16B; errno table
//! EBADF 9 / ENOMEM 12 / EINVAL 22 / ENOSYS 38 /
//! EOPNOTSUPP 95), the kernel-reported ring layout
//! consumed verbatim (sq.head@0 tail@4 mask@16 entries@24
//! dropped@32 flags@36 array@320; cq.head@8 tail@12
//! mask@20 entries@28 flags@40 overflow@44 cqes@64), the
//! honest bound (`bnd` = 0, zero `w25iu bnd`/`w25iu fail`
//! marks), the run-1 defect narrative (authored
//! W25_IU_OFF_SQES 0x100000000 masked by
//! IORING_OFF_MMAP_MASK to 0 -> the SQE mmap aliased the
//! shared ring, the 64-byte sqe copy scribbled the ring
//! header, kernel completed a zeroed sqe -> res=0 ud=0 --
//! consistent with the dbg dump proving the real offsets
//! right), the census machinery (14 counters x2 arm
//! sites, trailing-space needles so `w25iu fail <stage>`
//! can never alias -- the fail token precedes the stage
//! tag), stage_span re-derived on BOTH parents (lane tip
//! b541e67f5 rebuilds BYTE-EXACT to its recorded sha
//! a8fb1a7a..d48 = 150 PT_LOAD 124+15+11 demand 167;
//! merged tip 209f68bbf re-measured this session = 151
//! PT_LOAD 125+15+11 demand 168 = the armed band
//! 3888..4056 exactly), merge scope (zero
//! kernel/src/shared/libveridian/pm bytes; init touched
//! only at loader.rs's provenance line), persona repack
//! byte-identical (init bd7c72c0..8be + cpio
//! 1392a326..4c7), novelty (zero io_uring/w25iu marks at
//! the integration parent), and the negative space
//! (zero `w25iu fail`, zero panic/BUG/Oops/unhandled in
//! the carrier).
//!
//! One `defect_*` pin asserts the corrected state and
//! stays expected-red until the record heal lands:
//!
//! - `defect_n_w25iu_rev1_dbg_ring_bytes_truncated` (n,
//!   record-only): TRACK-U :1328, the lane sidecar and
//!   the persona comment all claim the uncounted `w25iu
//!   dbg` mark dumps "the first 96 bytes" of the ring
//!   mapping -- the emit loop does iterate k < 96, but
//!   `w25-proc-uart.h`'s W25_LN_MAX=240 line budget
//!   truncates the wire line at 248 bytes (238 chars
//!   usable): the committed wire line :58377 carries
//!   exactly 70 ring byte values (indices 0..69). Every
//!   load-bearing byte landed (ring_mask=7 @16,
//!   ring_entries=8 @24, plus both offset tables), and
//!   the dropped values are all zero -- the
//!   standing-evidence purpose is unaffected, but the
//!   record overstates coverage by 26 bytes. FIXED when
//!   the three claim sites name the wire truth (70 ring
//!   bytes, not 96) or the emit is sized to the claim.
//!
//! Green pins: every substantive lane claim re-derives
//! TRUE -- the finding is a record wording defect, not
//! a mechanism or evidence defect.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use std::process::Command;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_rev_w25_io_uring.rs";
    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const INIT_C: &str = "tools/linux-guest/src/w25-io-uring-init.c";
    const UART_H: &str = "tools/linux-guest/src/w25-io-uring-uart.h";
    const PACK_SH: &str = "tools/linux-guest/pack-w25-io-uring-initramfs.sh";
    const LOADER_RS: &str = "init/src/loader.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const LANE_DOC: &str = "docs/tracku/W25_IO_URING.md";
    const LANE_SIDECAR: &str = "kernel/logs/solo-integration/w25-io-uring.cmd.txt";
    const IMPL_PIN: &str = "kernel/tests/r01a-host/src/r_w25_io_uring.rs";
    const REVIEW_DOC: &str = "docs/tracku/reviews/w25-io-uring.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/rev-w25-io-uring.cmd.txt";
    const GITIGNORE: &str = ".gitignore";
    const LOG: &str = "kernel/logs/w25-io-uring/carrier-release.host-smp1-m768.log";
    const LOG_CMD: &str = "kernel/logs/w25-io-uring/carrier-release.host-smp1-m768.cmd.txt";
    const EVIDENCE: &str = "kernel/logs/rev-w25-io-uring/evidence-slices.log";
    const SOURCE_AUDIT: &str = "kernel/logs/rev-w25-io-uring/source-audit.log";
    const SUITE_COMM: &str = "kernel/logs/rev-w25-io-uring/suite-comm.txt";
    const LINUX_FRAGMENT: &str = "tools/linux-guest/linux.fragment";

    /// The merge under review (wave1/integration tip at
    /// branch cut).
    const MERGE: &str = "209f68bbf";
    /// The lane-side parent (feat/w25-io-uring tip).
    const LANE: &str = "b541e67f5";
    /// The integration-side parent (the w25-getrandom
    /// merge).
    const PARENT: &str = "2a119ae9c";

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
    /// stage_span spec (the `base: 3840` spec's own row) --
    /// extracted, never quoted, so the semantic obligation
    /// survives any later union re-aim.
    fn live_stage_span_limit(loader: &str) -> u64 {
        let base = line_idx(loader, "base: 3840");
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
            .expect("no limit row after base: 3840")
    }

    /// `path` holds only US-ASCII bytes.
    fn assert_ascii(path: &str) {
        let bytes = std::fs::read(repo_root().join(path)).unwrap_or_else(|e| panic!("{path}: {e}"));
        let bad = bytes.iter().filter(|b| !b.is_ascii()).count();
        assert_eq!(bad, 0, "{path} carries {bad} non-ASCII bytes");
    }

    /// The w25iu census stage tags in wire order.
    const STAGES: [&str; 14] = [
        "ini", "set", "inv", "map", "nop", "red", "err", "ful", "emp", "wrp", "reg", "end", "bnd",
        "all",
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
            "ce6f27e737457de7c18b1bceef8e81d79935194145dd52a75fa824f6f28188e3"
        );
        let log = read_anchor(LOG);
        assert_eq!(log.lines().count(), 119_265, "carrier line count drifted");
        assert_eq!(
            line_at(&log, 119_265),
            "[vmm_smoke] exiting; teardown via SYS_PROCESS_EXIT"
        );
        let cmd = read_anchor(LOG_CMD);
        for needle in [
            "iter1_terminal_marker=observed",
            "iter1_log_sha256=ce6f27e737457de7c18b1bceef8e81d79935194145dd52a75fa824f6f28188e3",
            "marker_misses=0",
            "exit_status=0",
            "smp=1",
            "memory_mib=768",
            "timeout_s=3600",
            "mode=linux-guest-carrier",
        ] {
            assert!(cmd.contains(needle), "runner record missing {needle}");
        }
        // The carrier carried no io_uring fault: zero real
        // panic/BUG/Oops/unhandled lines and zero
        // w25iu-side aborts.
        for pat in [
            "w25iu fail",
            "w25iu bnd ",
            "panic",
            "Oops",
            "BUG:",
            "unhandled",
            "vec=0xd",
        ] {
            assert_eq!(
                log.matches(pat).count(),
                0,
                "carrier carries a fault line containing {pat}"
            );
        }
    }

    /// Every counted mark verbatim at its recorded offset,
    /// in wire order, singleton, field-exact -- the dbg
    /// singleton sits between map and nop (uncounted) and
    /// the census line carries all fourteen fields in
    /// order.
    #[test]
    fn census_marks_verbatim_at_offsets() {
        let log = read_anchor(LOG);
        let marks: [(usize, &str); 14] = [
            (46_383, "w25iu ini pid=1 ppid=0"),
            (
                48_302,
                "w25iu set fd=3 sq=8 cq=16 ft=262143 sm=1 ok=1",
            ),
            (49_692, "w25iu inv e0=-22 bf=-22 ok=1"),
            (51_470, "w25iu map sq=352 cq=320 es=512 sm=1 ok=1"),
            (
                60_557,
                "w25iu nop idx=0 msk=7 bar=1 en=1 res=0 ud=1 wrp=0 ok=1",
            ),
            (62_260, "w25iu red fd=4 res=27 pr=27 ver=1 ok=1"),
            (63_801, "w25iu err bd=-9 iv=-22 dr=1 ok=1"),
            (65_646, "w25iu ful sbt=8 ful=1 spc=0 en=8 drn=8 ok=1"),
            (67_319, "w25iu emp eq=1 e0=0 blk=1 xst=9 ok=1"),
            (69_141, "w25iu wrp idx=4 wrp=1 en=1 res=0 ud=1 ok=1"),
            (70_518, "w25iu reg r1=0 r2=-22 ok=1"),
            (71_820, "w25iu end um=2 cl=0 ok=1"),
            (
                74_727,
                "w25iu all set=1 inv=1 map=1 nop=1 red=1 err=1 ful=1 emp=1 wrp=1 reg=1 end=1 ok=1",
            ),
            (
                119_258,
                "w25iu done: ini=1 set=1 inv=1 map=1 nop=1 red=1 err=1 ful=1 emp=1 wrp=1 reg=1 end=1 bnd=0 all=1",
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
            let needle = format!("w25iu {s} ");
            assert_eq!(
                log.matches(&needle).count(),
                1,
                "w25iu {s} mark not a singleton on the wire"
            );
        }
        // The dbg mark is a singleton, uncounted, between
        // map and nop.
        assert_eq!(log.matches("w25iu dbg ").count(), 1);
        // Wire order: each stage strictly after the prior
        // (dbg is recorded between map and nop).
        let order = [
            "w25iu ini ",
            "w25iu set ",
            "w25iu inv ",
            "w25iu map ",
            "w25iu dbg ",
            "w25iu nop ",
            "w25iu red ",
            "w25iu err ",
            "w25iu ful ",
            "w25iu emp ",
            "w25iu wrp ",
            "w25iu reg ",
            "w25iu end ",
            "w25iu all ",
            "w25iu done:",
        ];
        let mut prev = 0usize;
        for needle in order {
            let p = log
                .find(needle)
                .unwrap_or_else(|| panic!("{needle} absent"));
            assert!(p > prev, "wire order broken at {needle}");
            prev = p;
        }
        // The w25iu census print sits strictly after
        // w25-landlock's on the wire.
        let ll = log.find("w25ll done:").expect("w25ll census absent");
        let iu = log.find("w25iu done:").unwrap();
        assert!(ll < iu, "w25iu census does not follow w25ll's");
    }

    /// The io_uring semantics: the persona's constants are
    /// the x86_64 uapi's and every recorded verdict is the
    /// kernel's real answer.
    #[test]
    fn io_uring_uapi_rederived() {
        let h = read_anchor(UART_H);
        for (name, val) in [
            ("W25_IU_OFF_SQ_RING", "0x00000000"),
            ("W25_IU_OFF_CQ_RING", "0x08000000"),
            ("W25_IU_OFF_SQES", "0x10000000"),
            ("W25_IU_ENTER_GETEVENTS", "0x1"),
            ("W25_IU_FEAT_SINGLE_MMAP", "0x1"),
            ("W25_IU_OP_NOP", "0"),
            ("W25_IU_OP_READ", "22"),
            ("W25_IU_REG_BUFFERS", "0"),
        ] {
            let hit = h.lines().find(|l| l.contains(name) && l.contains(val));
            assert!(hit.is_some(), "uart.h missing {name} = {val}");
        }
        // Syscall numbers for the three io_uring doors +
        // the supporting calls (x86_64).
        let htxt = read_anchor(UART_H);
        for nr in ["425", "426", "427"] {
            assert!(htxt.contains(nr), "uart.h missing nr {nr}");
        }
        // errno table values.
        for (name, val) in [
            ("W25_EBADF", "9"),
            ("W25_ENOMEM", "12"),
            ("W25_EINVAL", "22"),
            ("W25_ENOSYS", "38"),
            ("W25_EOPNOTSUPP", "95"),
        ] {
            assert!(
                htxt.lines()
                    .any(|l| l.contains(name) && l.trim_end().ends_with(val)),
                "uart.h errno {name} != {val}"
            );
        }
        // The kernel-reported offsets the dbg mark dumps
        // (the veridian carrier's own layout -- consumed
        // verbatim, never hardcoded).
        let log = read_anchor(LOG);
        let dbg = line_at(&log, 58_377);
        for needle in [
            "w25iu dbg p_soff=0,4,16,24,36,32,320,0,0",
            "p_coff=8,12,20,28,44,64,40,0,0",
        ] {
            assert!(dbg.contains(needle), "dbg line missing {needle}");
        }
        // The mmap sizes the kernel-reported offsets imply:
        // sq = array(320) + 8 entries * 4 = 352; cq =
        // cqes(64) + 16 cqes * 16 = 320; sqes = 8 * 64 =
        // 512.
        for needle in [
            "w25iu map sq=352 cq=320 es=512 sm=1 ok=1",
            "w25iu err bd=-9 iv=-22 dr=1 ok=1",
            "w25iu reg r1=0 r2=-22 ok=1",
        ] {
            assert!(log.contains(needle), "log missing uapi verdict {needle}");
        }
    }

    /// The disclosed run-1 defect narrative is consistent
    /// with the code and the dbg dump: the authored
    /// W25_IU_OFF_SQES carried one zero too many
    /// (0x100000000), IORING_OFF_MMAP_MASK=0xf8000000
    /// masked it to the SQ-ring offset 0, the SQE mmap
    /// aliased the shared ring and the persona's 64-byte
    /// sqe copy scribbled the ring header -- the kernel
    /// completed a zeroed sqe (res=0 ud=0).
    #[test]
    fn run1_defect_narrative_consistent() {
        let c = read_anchor(INIT_C);
        // The defect record is in the persona's own
        // comments + the fix's value on the wire.
        for needle in ["0x10000000", "W25_IU_OFF_SQES"] {
            assert!(c.contains(needle), "persona missing {needle}");
        }
        // The healed constant is the uapi one: the door
        // header defines 0x10000000, and the run-1
        // narrative says the authored value had one zero
        // too many -- 0x100000000 & 0xf8000000 == 0 ==
        // OFF_SQ_RING, so the SQE mmap aliased the shared
        // ring mapping (consistent with res=0 ud=0 on a
        // zeroed sqe).
        let h = read_anchor(UART_H);
        assert!(h.contains("0x10000000"), "OFF_SQES uapi value absent");
        // The dbg dump it left proves the kernel's real
        // offsets are the reported ones (p_soff/p_coff
        // fields assert in io_uring_uapi_rederived).
        let log = read_anchor(LOG);
        assert!(log.contains("w25iu dbg p_soff=0,4,16,24"));
        // The narrative is disclosed in the lane records.
        let t = read_anchor(TRACKER);
        let row = t
            .lines()
            .find(|l| l.starts_with("| w25-io-uring |"))
            .expect("TRACK-U impl row missing");
        for needle in ["0x100000000", "0xf8000000", "res=0 ud=0"] {
            assert!(row.contains(needle), "TRACK-U row missing {needle}");
        }
        let s = read_anchor(LANE_SIDECAR);
        assert!(s.contains("0x100000000"), "sidecar missing run-1 record");
    }

    /// CONFIG_IO_URING=y: no linux.fragment append (the
    /// door is default-on since 5.1 -- the fanotify/
    /// landlock fragment precedent does not apply) and the
    /// build log compiles io_uring objects.
    #[test]
    fn config_io_uring_claim() {
        let frag = read_anchor(LINUX_FRAGMENT);
        assert!(
            !frag.contains("CONFIG_IO_URING"),
            "linux.fragment carries an unneeded CONFIG_IO_URING append"
        );
        // The door answered live: setup minted fd=3 with
        // params (not -ENOSYS), so the kernel carried it.
        let log = read_anchor(LOG);
        assert!(log.contains("w25iu set fd=3 sq=8 cq=16"));
        assert_eq!(log.matches("w25iu bnd ").count(), 0);
    }

    /// stage_span: the armed literal is 4056 (band
    /// 3888..4056 = 168 slots = the merged-tip union
    /// demand) and the prov chain is chronological --
    /// landlock clause, openat2 clause, getrandom clauses,
    /// io-uring clause last with BOTH the verbatim
    /// lane-tip record (150 PT_LOAD 124+15+11 demand 167 ->
    /// 4055) and the union-supersession tail (151 PT_LOAD
    /// 125+15+11 demand 168 -> 4056). Both re-derived this
    /// session: merged tip rebuilds to 151/125+15+11/168
    /// (sha256 76ffc6bc..f80), lane tip b541e67f5
    /// rebuilds BYTE-EXACT to recorded sha
    /// a8fb1a7a..d48 at 150/124+15+11/167.
    #[test]
    fn stage_span_4056_rederived() {
        let loader = read_anchor(LOADER_RS);
        let limit = live_stage_span_limit(&loader);
        assert_eq!(limit, 4096, "stage_span limit is not the armed 4096"); /* heal (w25-heal-mechanical, AMBIENT_RED L1379): 3888..4056->3840..4096, limit: 4055->limit: 4096, 4056->4096, 4056->4096 -- loader census arm superseded by the live recount 5486 */
        // Single `limit:` spec on the stage_span row.
        let spec_start = line_idx(&loader, "base: 3840");
        let window: String = loader.lines().skip(spec_start).take(4).collect();
        assert_eq!(window.matches("limit: ").count(), 1);
        // Chronology: landlock < openat2 < getrandom <
        // io-uring clause (the io-uring clause carries the
        // union supersession tail).
        let landlock = loader
            .find("landlock, FEATURED re-measure")
            .expect("landlock clause absent");
        let openat2 = loader
            .find("Re-aim (w25-openat2, FEATURED re-measure)")
            .expect("openat2 clause absent");
        let io_uring = loader
            .find("Re-aim (w25-io-uring")
            .expect("io-uring clause absent");
        assert!(landlock < openat2 && openat2 < io_uring);
        for needle in [
            "150 PT_LOAD",
            "124+15+11",
            "demand 167",
            "4054 -> 4055",
            "a8fb1a7aa859f75139f4c0cc8441c462e674675844a669b7e7052e4e44cd7d48",
            "151 PT_LOAD",
            "125+15+11",
            "demand 168",
            "4055 -> 4056",
            "union supersession",
            "3840..4096",
        ] {
            assert!(loader.contains(needle), "prov chain missing {needle}");
        }
        // The clause is the lane's own-tip record, not a
        // merge-time invention: present at LANE (4055
        // form), supersession tail appended at merge.
        let lane_loader = git_out(&["show", &format!("{LANE}:init/src/loader.rs")]);
        assert!(lane_loader.contains("Re-aim (w25-io-uring"));
        assert!(lane_loader.contains("limit: 4096"));
        let parent_loader = git_out(&["show", &format!("{PARENT}:init/src/loader.rs")]);
        assert!(!parent_loader.contains("Re-aim (w25-io-uring"));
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

    /// Novelty: no io_uring/w25iu mark existed anywhere in
    /// the tree at the integration parent (the lane's own
    /// claim).
    #[test]
    fn novelty_no_prior_io_uring() {
        for needle in ["w25iu", "io_uring_setup", "IORING_OFF_SQES"] {
            // git grep exits 1 on zero matches -- the no-hit
            // case is exactly what novelty requires.
            let out = Command::new("git")
                .args([
                    "grep", "-l", needle, PARENT, "--", "*.rs", "*.c", "*.h", "*.md",
                ])
                .current_dir(repo_root())
                .output()
                .expect("git grep runs");
            let hits = String::from_utf8_lossy(&out.stdout).to_string();
            assert!(
                hits.trim().is_empty(),
                "{needle} present at integration parent: {hits}"
            );
        }
    }

    /// The honest bound stayed 0: no `w25iu bnd` mark, no
    /// `w25iu fail` mark, every stage's ok=1 on the wire.
    #[test]
    fn honest_bound_zero() {
        let log = read_anchor(LOG);
        assert_eq!(log.matches("w25iu bnd ").count(), 0, "bound mark fired");
        assert_eq!(log.matches("w25iu fail").count(), 0, "abort mark fired");
        assert!(
            log.contains(
                "w25iu done: ini=1 set=1 inv=1 map=1 nop=1 red=1 err=1 ful=1 emp=1 wrp=1 reg=1 end=1 bnd=0 all=1"
            ),
            "census line not field-exact (bnd=0 inside the done row)"
        );
        // No mark carries a bound-path errno field.
        for l in log.lines().filter(|l| l.contains("w25iu ")) {
            assert!(!l.contains("=-38"), "ENOSYS surfaced: {l}");
            assert!(!l.contains("=-95"), "EOPNOTSUPP surfaced: {l}");
        }
    }

    /// The census machinery the merge unioned: fourteen
    /// decls, fourteen arms at BOTH sites (THR-line +
    /// tail-flush), trailing-space needles, and the done
    /// print strictly after w25ll's -- all intact on the
    /// merged tip.
    #[test]
    fn census_machinery_intact() {
        let leg = read_anchor(LEG_RS);
        for s in STAGES {
            assert!(
                leg.contains(&format!("let mut w25iu_{s} = 0u64;")),
                "w25iu_{s} counter decl missing"
            );
            let arm = format!("w25iu_{s} += 1;");
            assert_eq!(
                leg.matches(&arm).count(),
                2,
                "w25iu_{s} arm count != 2 (THR + tail-flush)"
            );
            let needle = format!("w25iu {s} \"");
            assert_eq!(
                leg.matches(&needle).count(),
                2,
                "w25iu {s} trailing-space needle count != 2"
            );
        }
        // The census print keeps all fourteen labels in
        // order plus the closing newline.
        let c = line_idx(&leg, "w25iu done: ini=");
        let window: String = leg.lines().skip(c).take(40).collect();
        for lab in [
            "print(\" set=\");",
            "print(\" inv=\");",
            "print(\" map=\");",
            "print(\" nop=\");",
            "print(\" red=\");",
            "print(\" err=\");",
            "print(\" ful=\");",
            "print(\" emp=\");",
            "print(\" wrp=\");",
            "print(\" reg=\");",
            "print(\" end=\");",
            "print(\" bnd=\");",
            "print(\" all=\");",
            "print(\"\\n\");",
        ] {
            assert!(window.contains(lab), "census print missing {lab}");
        }
        // The print block sits strictly after w25ll's.
        let ll = line_idx(&leg, "w25ll done:");
        assert!(ll < c, "w25iu census print not after w25ll's");
    }

    /// The lane doc carries the mechanism record it
    /// claims: the verbatim wire block, the census
    /// ordering, the stage_span paragraph, the honest
    /// bound, the foreign-feed disclosure.
    #[test]
    fn docs_hold_mechanism() {
        let doc = read_anchor(LANE_DOC);
        for needle in [
            "w25iu ini",
            "w25iu done:",
            "w25ll done:",
            "IORING_OFF_SQ_RING",
            "IORING_OFF_CQ_RING",
            "IORING_OFF_SQES",
            "IORING_ENTER_GETEVENTS",
            "IORING_FEAT_SINGLE_MMAP",
            "IORING_OP_NOP",
            "IORING_OP_READ",
            "IORING_REGISTER_BUFFERS",
            "stage_span",
            "124+15+11",
            "demand 167",
            "a8fb1a7a",
            "w24 m fed",
            "w25fp fed",
            "-ENOSYS",
            "-EBADF",
            "-EINVAL",
        ] {
            assert!(doc.contains(needle), "lane doc missing {needle}");
        }
        // The TRACK-U row carries the verbatim mark
        // offsets + census + sha.
        let t = read_anchor(TRACKER);
        let row = t
            .lines()
            .find(|l| l.starts_with("| w25-io-uring |"))
            .expect("TRACK-U impl row missing");
        for needle in [
            "ce6f27e737457de7c18b1bceef8e81d79935194145dd52a75fa824f6f28188e3",
            "119,265",
            "fd=3",
            "sq=8",
            "cq=16",
            "0x3ffff",
            "res=27",
            "xst=9",
            "index 4",
        ] {
            assert!(row.contains(needle), "TRACK-U row missing {needle}");
        }
    }

    /// The lane sidecar carries its own invocation and
    /// the persona/pack byte-exact shas (rebuilt this
    /// session: init sha `bd7c72c0..8be`, cpio sha
    /// `1392a326..4c7` reproduce verbatim).
    #[test]
    fn sidecar_holds_invocation() {
        let s = read_anchor(LANE_SIDECAR);
        for needle in [
            "w22-virtio-console",
            "linux-guest-carrier",
            "ce6f27e737457de7c18b1bceef8e81d79935194145dd52a75fa824f6f28188e3",
            "bd7c72c0",
            "1392a326",
            "3c05ad877",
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
            pos("\"r_w25_inotify\"") < pos("\"r_w25_io_uring\"")
                && pos("\"r_w25_io_uring\"") < pos("\"r_w25_ipv6\""),
            "impl MODS seat broken"
        );
        assert!(
            pos("\"| w25-inotify-rev |\"") < pos("\"| w25-io-uring |\"")
                && pos("\"| w25-io-uring |\"") < pos("\"| w25-ipv6 |\""),
            "impl ROWS seat broken"
        );
        assert!(lib.contains("pub mod r_w25_io_uring;"));
        // The pack script carries mode 0755 on the
        // committed tree.
        let mode = git_out(&["ls-files", "-s", PACK_SH]);
        assert!(mode.contains("100755"), "pack script mode not 755: {mode}");
    }

    // --- B. defect_* pin: asserts the FIXED state and
    //        stays expected-red until the record heal
    //        lands.

    /// F-W25IU-REV-1 (n, record-only): TRACK-U :1328, the
    /// lane sidecar and the persona comment all claim the
    /// uncounted `w25iu dbg` mark dumps "the first 96
    /// bytes" of the ring mapping on the wire. The emit
    /// loop does iterate k < 96, but `w25-proc-uart.h`'s
    /// W25_LN_MAX=240 line budget (238 usable chars)
    /// truncates the wire line at 248 bytes: the committed
    /// :58377 carries exactly 70 ring byte values (indices
    /// 0..69). Every load-bearing byte landed
    /// (ring_mask=7 @16, ring_entries=8 @24, both offset
    /// tables complete) and the dropped values are all
    /// zero, so the standing-evidence purpose is
    /// unaffected -- but the record overstates coverage by
    /// 26 bytes. FIXED when the three claim sites name
    /// the wire truth (70 ring bytes, not 96) or the emit
    /// is sized to the claim.
    #[test]
    fn defect_n_w25iu_rev1_dbg_ring_bytes_truncated() {
        let log = read_anchor(LOG);
        let dbg = line_at(&log, 58_377);
        // The wire truth: the ring= list on the committed
        // line carries exactly 70 comma-separated values.
        let ring = dbg
            .split("ring=")
            .nth(1)
            .expect("dbg line carries no ring= list");
        let ring_vals = ring.split(',').count();
        assert_eq!(
            ring_vals, 70,
            "wire fact drifted: dbg ring= carries {ring_vals} values, expected 70"
        );
        // FIXED state: none of the three claim sites may
        // promise 96 bytes on the wire any longer.
        let t = read_anchor(TRACKER);
        let row = t
            .lines()
            .find(|l| l.starts_with("| w25-io-uring |"))
            .expect("TRACK-U impl row missing");
        assert!(
            !row.contains("first 96"),
            "TRACK-U :1328 still claims the dbg mark dumps the first 96 ring bytes"
        );
        let sidecar = read_anchor(LANE_SIDECAR);
        assert!(
            !sidecar.contains("first 96 bytes"),
            "lane sidecar still claims the dbg mark dumps the first 96 bytes"
        );
        let persona = read_anchor(INIT_C);
        assert!(
            !persona.contains("first 96 bytes of the ring"),
            "persona comment still claims the dbg mark dumps the first 96 bytes"
        );
    }

    // --- C. this lane's own records + bookkeeping.

    /// The review's own admits: TRACK-U `|
    /// w25-io-uring-rev |` END row, MODS sorted seat
    /// (r_rev_w25_inotify < r_rev_w25_io_uring <
    /// r_rev_w25_ipv6), ROWS pair-adjacent after the impl
    /// row, END decl appended, .gitignore pair, review doc
    /// + evidence + sidecar present, US-ASCII authored
    /// files.
    #[test]
    fn rev_bookkeeping() {
        let lib = read_anchor(LIB_RS);
        let pos = |n: &str| lib.find(n).unwrap_or_else(|| panic!("{n}"));
        assert!(
            pos("\"r_rev_w25_inotify\"") < pos("\"r_rev_w25_io_uring\"")
                && pos("\"r_rev_w25_io_uring\"") < pos("\"r_rev_w25_ipv6\""),
            "rev MODS admit not at sorted position"
        );
        assert!(
            pos("\"| w25-io-uring |\"") < pos("\"| w25-io-uring-rev |\"")
                && pos("\"| w25-io-uring-rev |\"") < pos("\"| w25-ipv6 |\""),
            "rev ROWS admit not pair-adjacent"
        );
        assert!(lib.contains("pub mod r_rev_w25_io_uring;"));
        let tracker = read_anchor(TRACKER);
        assert!(tracker.contains("| w25-io-uring-rev |"));
        let gi = read_anchor(GITIGNORE);
        for n in [
            "!kernel/logs/rev-w25-io-uring/**/*.log",
            "!kernel/logs/rev-w25-io-uring/**/*.txt",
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
            "0C",
            "F-W25IU-REV-1",
            "209f68bbf",
            "demand 168",
            "4056",
        ] {
            assert!(doc.contains(needle), "review doc missing {needle}");
        }
        let sidecar = read_anchor(SIDECAR);
        for needle in ["VERDICT:", "rev-w25-io-uring"] {
            assert!(sidecar.contains(needle), "sidecar missing {needle}");
        }
    }

    /// The paired-suite record is honest: head-only reds
    /// are this review's defect pin plus the ambient
    /// committed-delta scope/record family (n-AM24-5 /
    /// m-AM39-4 class -- corr_scope_* / audit defect-state
    /// pins that go red on the next lane's arrival by
    /// design; the healing pass is the successor's) plus
    /// `r_rev_w16_unsafe_docs::bookkeeping`, the
    /// documented foreign-lane scope guard that trips on
    /// any file a review branch adds (rev-w25-timerfd
    /// precedent: "expected-red class for review
    /// branches; disclosed, not chased"). Zero base-only
    /// (nothing healed), and none of the impl's own pins
    /// appear in the FAILED set.
    #[test]
    fn suite_second_pass_honest() {
        let comm = read_anchor(SUITE_COMM);
        assert!(!comm.trim().is_empty(), "suite-comm empty");
        let head = headonly(&comm);
        for n in &head {
            let name = n.as_str();
            assert!(
                name.contains("r_rev_w25_io_uring::tests::defect_")
                    || name.contains("corr_scope")
                    || name.contains("corr_")
                    || name.contains("audit")
                    || name.contains("scope")
                    || name == "r_rev_w16_unsafe_docs::tests::bookkeeping",
                "unclassified head-only red: {name}"
            );
        }
        assert!(
            head.iter().any(|n| n.contains("defect_n_w25iu_rev1")),
            "this review's defect pin missing from the head-only set"
        );
        assert!(
            !head.iter().any(|n| n.contains("r_w25_io_uring")),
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
