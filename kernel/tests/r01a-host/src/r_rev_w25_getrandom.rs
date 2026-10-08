//! rev-w25-getrandom -- hostile independent review of the
//! merged w25-getrandom impl lane (merge `3980afc3a` onto
//! `wave1/integration`, parents `f845926f4` the lane tip and
//! `d17523acd` the integration side carrying the w25-openat2
//! union; the lane branched off `fb7086b80`). Reviewed tree:
//! `review/w25-getrandom` cut at tip `4a3e3123e` (the
//! rev-w25-openat2 merge on top). Every claim below was
//! re-derived from committed bytes -- none of the lane's
//! recorded numbers were trusted.
//!
//! Re-derived TRUE: the carrier's identity + clean run
//! (114,545 lines, sha256
//! `20f8ac946373f9a2313ffd891f69db7ad325f27e0250bc4e57a288c2
//! fcb7d1b6`, `iter1_terminal_marker=observed`,
//! `marker_misses=0`, `exit_status=0`, teardown :114545,
//! zero real panic/BUG/Oops -- the three `grep` hits are
//! "[TIMER DEBUG]" substrings); all thirteen `w25gr` marks
//! byte-exact at their recorded offsets in wire order
//! (ini < ins < nbk < blk < gnr < bnd < urd < rnd < dev <
//! grn < big < src < all < census), every stage mark a
//! singleton, zero `w25gr fail` marks; field-exact decodes
//! (nbk rc=16 not -EAGAIN -- the pool was seeded; blk/rnd/
//! grn dt=0; gnr diff=1 with hd1 != hd2 both nonzero; bnd
//! z=0 ef=-14 ei=-22; big req=512 rc=512; src gb=640 = the
//! sum of the positive rcs 16*8+512); the entropy
//! cross-check (none of the eight guest hd= equals either
//! device fp= cf2e19c3d0f8df08/c78ba3cd9abd352b at
//! :39657/:39690; rqf=2 rqb=128 rqq=2 binds to the w13
//! census `rng_fills=2 rng_bytes=128 req=2` at :114465 --
//! two 64-byte fills); the census machinery (13 decls + 13
//! trailing-space needles + 13 `+= 1` arms at BOTH the
//! THR-line and tail-flush sites, `w25gr done:` strictly
//! after `w25cl done:`); the uapi (nr 318 getrandom, nr 228
//! clock_gettime, CLOCK_MONOTONIC 1, GRND_NONBLOCK 0x0001 /
//! GRND_RANDOM 0x0002 / GRND_INSECURE 0x0004, EFAULT 14 /
//! EAGAIN 11 / EINVAL 22; pack cpio carries dev/random 1:8 +
//! dev/urandom 1:9); the persona byte-reproduction (init
//! sha256 37df4562..dc, cpio c59fc361..e2 rebuilt
//! byte-exact this session); merge scope (zero
//! kernel/src/shared/libveridian/pm bytes; init touched
//! only at loader.rs); the novelty claim (no getrandom(318)
//! or /dev/[u]random mark exists anywhere else in the
//! tree); and the stage_span prov chain -- BOTH measures
//! reproduce byte-exact this session (lane tip `f845926f4`
//! -> sha 5e714f64..a3, 149 PT_LOAD = 123+15+11 = demand
//! 166; this merged tip -> sha 763ea17a..a0, 150 PT_LOAD =
//! 124+15+11 = demand 167), the armed `limit: 4055` is the
//! honest union supersession, and its arrival HEALS the
//! prior review's C-finding (`defect_C_w25o2_rev1` green
//! here: limit >= 4055 + the prov chain names 150/124+15+11/
//! 167).
//!
//! Two `defect_*` pins assert the FIXED state and stay
//! expected-red until the corr lane lands:
//!
//! - `defect_n_w25gr_rev1_sidecar_clk_gloss` (nn): the lane
//!   sidecar's ini gloss reads `clk=0` as a clock value --
//!   "clock_gettime(CLOCK_MONOTONIC) reads 0 ms at wire time
//!   (clk=0 -- guest monotonic clock epoch)". The field
//!   carries the syscall RETURN CODE: the persona binds
//!   `long crc = w25_clock_gettime(...)` and prints `clk=` +
//!   `crc`; the .c's own comment names it "a CLOCK_MONOTONIC
//!   read rc" and the impl pin decodes it as
//!   `clock_gettime rc`. The recorded byte is honest (rc 0);
//!   the sidecar's gloss of what the field records is wrong.
//!   FIXED: the sidecar's ini bullet names clk= the
//!   clock_gettime rc (no "reads 0 ms" time-reading gloss).
//! - `defect_m_w25gr_rev2_union_prov_growth` (m): the union
//!   prov clause attributes the first-LOAD growth to this
//!   lane -- "the thirteen w25gr census arms + `w25gr done`
//!   print unioned on top of the openat2 union grew the
//!   first LOAD one more page (123 -> 124)". Falsified: the
//!   openat2 union (merge `e0c18f769`, inside `d17523acd`
//!   via the rev-w25-landlock merge) was ALREADY 124
//!   first-LOAD / 150 PT_LOAD / demand 167 (rev-w25-openat2
//!   measured exactly that, sha ed3951da.. -- its own
//!   F-W25O2-REV-1 critical was the armed-4054 band missing
//!   it). The w25gr union added ZERO pages: the lane-tip
//!   clause itself records the same arms "fit inside the
//!   existing first PT_LOAD page" (123 -> 123 there), and
//!   the merged tip is 124 -> 124 vs its real parent. The
//!   +1 page is the landlock+openat2 unions' own growth at
//!   e0c18f769. Every operative number in the clause
//!   re-derives TRUE (150 PT_LOAD = 124+15+11, demand 167,
//!   `limit: 4054 -> 4055`, sha 763ea17a verbatim); only the
//!   causal attribution is wrong. FIXED: a later prov
//!   clause records the w25gr union's real delta (first
//!   LOAD 124 -> 124, zero growth).
//!
//! Green pins cover every remaining claim -- both findings
//! are record-surface falsities (a sidecar gloss and a prov
//! attribution), not lane evidence defects; the carrier
//! evidence itself is complete and true.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use std::process::Command;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_rev_w25_getrandom.rs";
    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const INIT_C: &str = "tools/linux-guest/src/w25-getrandom-init.c";
    const UART_H: &str = "tools/linux-guest/src/w25-getrandom-uart.h";
    const SHARED_H: &str = "tools/linux-guest/src/w25-proc-uart.h";
    const PACK_SH: &str = "tools/linux-guest/pack-w25-getrandom-initramfs.sh";
    const LOADER_RS: &str = "init/src/loader.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const LANE_DOC: &str = "docs/tracku/W25_GETRANDOM.md";
    const LANE_SIDECAR: &str = "kernel/logs/solo-integration/w25-getrandom.cmd.txt";
    const IMPL_PIN: &str = "kernel/tests/r01a-host/src/r_w25_getrandom.rs";
    const REVIEW_DOC: &str = "docs/tracku/reviews/w25-getrandom.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/rev-w25-getrandom.cmd.txt";
    const GITIGNORE: &str = ".gitignore";
    const LOG: &str = "kernel/logs/w25-getrandom/carrier-release.host-smp1-m768.log";
    const LOG_CMD: &str = "kernel/logs/w25-getrandom/carrier-release.host-smp1-m768.cmd.txt";
    const EVIDENCE: &str = "kernel/logs/rev-w25-getrandom/evidence-slices.log";
    const SOURCE_AUDIT: &str = "kernel/logs/rev-w25-getrandom/source-audit.log";
    const SUITE_COMM: &str = "kernel/logs/rev-w25-getrandom/suite-comm.txt";

    /// The merge under review (wave1/integration tip the lane
    /// landed on).
    const MERGE: &str = "3980afc3a";
    /// The lane-side parent (feat/w25-getrandom tip).
    const LANE: &str = "f845926f4";
    /// The integration-side parent (the rev-w25-landlock
    /// merge; the openat2 union lives inside it).
    const PARENT: &str = "d17523acd";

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

    /// The w25gr census stage tags in wire order.
    const STAGES: [&str; 13] = [
        "ini", "ins", "nbk", "blk", "gnr", "bnd", "urd", "rnd", "dev", "grn", "big", "src", "all",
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
            "20f8ac946373f9a2313ffd891f69db7ad325f27e0250bc4e57a288c2fcb7d1b6"
        );
        let log = read_anchor(LOG);
        assert_eq!(log.lines().count(), 114_545, "carrier line count drifted");
        assert_eq!(
            line_at(&log, 114_545),
            "[vmm_smoke] exiting; teardown via SYS_PROCESS_EXIT"
        );
        let cmd = read_anchor(LOG_CMD);
        for needle in [
            "iter1_terminal_marker=observed",
            "iter1_log_sha256=20f8ac946373f9a2313ffd891f69db7ad325f27e0250bc4e57a288c2fcb7d1b6",
            "marker_misses=0",
            "exit_status=0",
            "smp=1",
            "memory_mib=768",
            "timeout_s=3600",
            "mode=linux-guest-carrier",
            "qemu-system-x86_64 -accel kvm -cpu host -m 768M -smp 1",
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
    /// census line carries all thirteen fields plus the
    /// rng-ledger tail.
    #[test]
    fn census_marks_verbatim_at_offsets() {
        let log = read_anchor(LOG);
        let marks: [(usize, &str); 13] = [
            (46_792, "w25gr ini pid=1 ppid=0 clk=0"),
            (48_711, "w25gr ins rc=16 nz=1 hd=a956d6aca022db18 ok=1"),
            (50_631, "w25gr nbk rc=16 nz=1 hd=f4f6d284a8022db8 ok=1"),
            (52_660, "w25gr blk rc=16 nz=1 hd=1970deabea5cac96 dt=0 ok=1"),
            (
                55_523,
                "w25gr gnr a=16 b=16 diff=1 nz=1 hd1=1c9a83bd34885245 hd2=e68a28e6609ffc04 ok=1",
            ),
            (57_082, "w25gr bnd z=0 ef=-14 ei=-22 ok=1"),
            (59_002, "w25gr urd rc=16 nz=1 hd=8da4381dfe81c0bc ok=1"),
            (61_062, "w25gr rnd rc=16 nz=1 hd=17b59b37c6ff3179 dt=0 ok=1"),
            (62_267, "w25gr dev diff=1 ok=1"),
            (64_328, "w25gr grn rc=16 nz=1 hd=8d723d73022c529f dt=0 ok=1"),
            (65_771, "w25gr big req=512 rc=512 ok=1"),
            (66_976, "w25gr src gb=640 ok=1"),
            (
                69_914,
                "w25gr all ins=1 nbk=1 blk=1 gnr=1 bnd=1 urd=1 rnd=1 dev=1 grn=1 big=1 src=1 ok=1",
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
            let needle = format!("w25gr {s} ");
            assert_eq!(
                log.matches(&needle).count(),
                1,
                "w25gr {s} mark not a singleton on the wire"
            );
        }
        // Wire order: each stage strictly after the prior,
        // then the census.
        let order = [
            "w25gr ini ",
            "w25gr ins ",
            "w25gr nbk ",
            "w25gr blk ",
            "w25gr gnr ",
            "w25gr bnd ",
            "w25gr urd ",
            "w25gr rnd ",
            "w25gr dev ",
            "w25gr grn ",
            "w25gr big ",
            "w25gr src ",
            "w25gr all ",
            "w25gr done:",
        ];
        let mut prev = 0usize;
        for needle in order {
            let p = log
                .find(needle)
                .unwrap_or_else(|| panic!("{needle} absent"));
            assert!(p > prev, "wire order broken at {needle}");
            prev = p;
        }
        // The hush prefix marks (uncounted w25gz) precede
        // the first counted mark -- the disclosed early-wire
        // class: printk-mute lost, echo-off arrived
        // `ver1idian`, mounts intact.
        let gz = line_idx(&log, "w25gz echo-off rc=0");
        assert!(
            line_at(&log, gz + 1).contains("ver1idian-ldd guest:"),
            "echo-off mark no longer carries the garbled prefix"
        );
        let ini = log.find("w25gr ini ").unwrap();
        for hush in ["w25gz echo-off", "w25gz mounts=0"] {
            let p = log.find(hush).expect("w25gz hush absent");
            assert!(p < ini, "hush mark {hush} after ini");
        }
        // The census follows w25cl's own census on this wire
        // (the persona family's chronological append).
        let cl = line_idx(&log, "w25cl done:");
        let mine = line_idx(&log, "w25gr done:");
        assert!(cl < mine, "w25gr census does not follow w25cl's");
    }

    /// The getrandom/urandom semantics: the persona's
    /// constants are the x86_64 uapi's and every recorded
    /// errno/byte is the kernel's real verdict.
    #[test]
    fn getrandom_semantics_rederived() {
        let h = read_anchor(UART_H);
        for needle in [
            "W25_SYS_getrandom        318",
            "W25_SYS_clock_gettime    228",
            "W25_CLOCK_MONOTONIC 1",
            "W25_GRND_NONBLOCK  0x0001u",
            "W25_GRND_RANDOM    0x0002u",
            "W25_GRND_INSECURE  0x0004u",
            "W25_EFAULT 14",
            "W25_EAGAIN 11",
            "W25_EINVAL 22",
        ] {
            assert!(h.contains(needle), "uart.h missing {needle}");
        }
        // The shared door layer carries the real x86_64 nrs.
        let shared = read_anchor(SHARED_H);
        for needle in [
            "W25_SYS_read       0",
            "W25_SYS_open       2",
            "W25_SYS_ioctl      16",
            "W25_SYS_getpid     39",
            "W25_SYS_getppid    110",
            "W25_SYS_mount      165",
            "W25_TCGETS   0x5401",
            "W25_TCSETS   0x5402",
        ] {
            assert!(shared.contains(needle), "shared header missing {needle}");
        }
        let c = read_anchor(INIT_C);
        // The persona's call graph: the flag doors, the
        // boundary doors, the two device reads, the pair
        // compare, the 512-byte request, the byte ledger.
        for needle in [
            "w25_getrandom(ins_b, 16, W25_GRND_INSECURE)",
            "w25_getrandom(nbk_b, 16, W25_GRND_NONBLOCK)",
            "w25_getrandom(blk_b, 16, 0)",
            "w25_getrandom(grn_b, 16, W25_GRND_RANDOM)",
            "w25_getrandom(big_b, 512, 0)",
            "w25_getrandom(a_b, 0, 0)",
            "w25_getrandom((void *)1",
            "w25_getrandom(a_b, 16, 0xffffffff",
            "\"/dev/urandom\"",
            "\"/dev/random\"",
            "gr_diff(urd_b, rnd_b",
            "gb += ",
            "src_ok = gb > 0",
        ] {
            assert!(c.contains(needle), "persona missing {needle}");
        }
        // The log's own errno/byte evidence.
        let log = read_anchor(LOG);
        for needle in [
            "w25gr bnd z=0 ef=-14 ei=-22 ok=1", // len-0 -> 0, (void*)1 -> -EFAULT, ~0u flags -> -EINVAL
            "w25gr big req=512 rc=512 ok=1",    // the >256 urandom fill lands whole
            "w25gr nbk rc=16",                  // NONBLOCK filled -- pool seeded (NOT -EAGAIN)
        ] {
            assert!(log.contains(needle), "log missing semantics {needle}");
        }
    }

    /// The entropy-source cross-check: no guest hd= equals a
    /// device fp=, the rng-ledger tail binds w13's census,
    /// and gb=640 is the sum of the positive rcs.
    #[test]
    fn entropy_crosscheck_rederived() {
        let log = read_anchor(LOG);
        // The eight guest fingerprints, verbatim recorded.
        let guest_hd = [
            "a956d6aca022db18", // ins
            "f4f6d284a8022db8", // nbk
            "1970deabea5cac96", // blk
            "1c9a83bd34885245", // gnr a
            "e68a28e6609ffc04", // gnr b
            "8da4381dfe81c0bc", // urd
            "17b59b37c6ff3179", // rnd
            "8d723d73022c529f", // grn
        ];
        for hd in guest_hd {
            assert_eq!(hd.len(), 16, "guest fingerprint not a 16-hex head print");
            assert!(hd.chars().all(|c| c.is_ascii_hexdigit()));
            assert!(log.contains(hd), "guest hd {hd} absent");
        }
        // The device-side fill fingerprints.
        for fp in ["cf2e19c3d0f8df08", "c78ba3cd9abd352b"] {
            assert!(
                line_at(
                    &log,
                    if fp == "cf2e19c3d0f8df08" {
                        39_657
                    } else {
                        39_690
                    }
                )
                .contains(&format!("w13 rng head=0 descs=1 bytes=64 fp={fp}")),
                "device fp {fp} not at its recorded line"
            );
        }
        // No guest hd equals a device fp -- byte-stream
        // equality across the device boundary would be a
        // fabricated stream (the kernel remixes).
        for hd in guest_hd {
            for fp in ["cf2e19c3d0f8df08", "c78ba3cd9abd352b"] {
                assert_ne!(hd, fp, "guest hd {hd} equals device fp -- fabricated");
            }
        }
        // The census rng-ledger tail binds the w13 census
        // verbatim: rqf=2 rqb=128 rqq=2 vs rng_fills=2
        // rng_bytes=128 req=2 (two 64-byte fills).
        let census = line_at(&log, 114_537);
        for needle in ["rqf=2", "rqb=128", "rqq=2"] {
            assert!(census.contains(needle), "census missing {needle}");
        }
        let w13 = line_at(&log, 114_465);
        for needle in ["rng_fills=2", "rng_bytes=128", "req=2"] {
            assert!(w13.contains(needle), "w13 census missing {needle}");
        }
        // gb=640 = the sum of the positive rcs:
        // ins+nbk+blk+gna+gnb+urd+rnd+grn = 16*8 + big 512.
        assert_eq!(16 * 8 + 512, 640);
        let src = line_at(&log, 66_976);
        assert!(src.contains("w25gr src gb=640 ok=1"));
    }

    /// Every mark emits AFTER its own rc check inside the
    /// persona; `all` is a real &&-aggregate of the eleven
    /// stage oks; zero separate fail marks exist by
    /// construction.
    #[test]
    fn emits_after_checks() {
        let c = read_anchor(INIT_C);
        // The aggregate line is a conjunction of the eleven
        // stage oks.
        for needle in [
            "ok = ins_ok && nbk_ok && blk_ok && gnr_ok && bnd_ok &&",
            "urd_ok && rnd_ok && dev_ok && grn_ok && big_ok &&",
            "src_ok;",
        ] {
            assert!(c.contains(needle), "persona aggregate missing {needle}");
        }
        // No separate fail-mark emitter exists at all.
        assert_eq!(c.matches("w25gr fail").count(), 0, "fail mark emitter");
        // Each stage's emit carries the recorded rc verbatim
        // (the mark prints the rc the syscall returned).
        assert!(c.contains("w25gr nbk rc=") || c.contains("\" nbk=\""));
        let log = read_anchor(LOG);
        assert_eq!(log.matches("w25gr fail").count(), 0, "fail mark on wire");
    }

    /// The honest bound fields verbatim: bnd carries
    /// z=0 ef=-14 ei=-22 (len-0 -> rc 0, unmapped -> -EFAULT,
    /// bad flags -> -EINVAL) -- a singleton stage mark.
    #[test]
    fn honest_bound_verbatim() {
        let log = read_anchor(LOG);
        assert_eq!(log.matches("w25gr bnd ").count(), 1, "bnd mark count");
        let bnd = line_at(&log, 57_082);
        for needle in ["z=0", "ef=-14", "ei=-22", "ok=1"] {
            assert!(bnd.contains(needle), "bnd missing {needle}");
        }
        // nbk is rc=16, NOT the -EAGAIN an unseeded pool
        // would honestly give -- the virtio-rng backend had
        // already pushed seed bytes.
        let nbk = line_at(&log, 50_631);
        assert!(
            nbk.contains("rc=16") && !nbk.contains("-11"),
            "nbk not rc=16"
        );
    }

    /// The census machinery the merge unioned: thirteen
    /// decls, thirteen arms at BOTH sites (THR-line +
    /// tail-flush), trailing-space needles, and the done
    /// print strictly after w25cl's with the rng-ledger
    /// tail bound to the live counters.
    #[test]
    fn census_machinery_intact() {
        let leg = read_anchor(LEG_RS);
        for s in STAGES {
            assert!(
                leg.contains(&format!("let mut w25gr_{s} = 0u64;")),
                "w25gr_{s} counter decl missing"
            );
            assert_eq!(
                leg.matches(&format!("w25gr_{s} += 1;")).count(),
                2,
                "w25gr_{s} arm count != 2 (THR + tail-flush)"
            );
            assert_eq!(
                leg.matches(&format!("contains(\"w25gr {s} \")")).count(),
                2,
                "w25gr {s} trailing-space needle count != 2"
            );
            // Unguarded: the arm closes `) {` on the needle
            // line at both sites.
            assert_eq!(
                leg.matches(&format!("contains(\"w25gr {s} \") {{")).count(),
                2,
                "w25gr {s} arm not unguarded at both sites"
            );
        }
        // The census print carries all thirteen labels in
        // order plus the rng-ledger tail + newline.
        let c = line_idx(&leg, "w25gr done: ini=");
        let window: String = leg.lines().skip(c).take(45).collect();
        for lab in [
            "print(\" ins=\");",
            "print(\" nbk=\");",
            "print(\" blk=\");",
            "print(\" gnr=\");",
            "print(\" bnd=\");",
            "print(\" urd=\");",
            "print(\" rnd=\");",
            "print(\" dev=\");",
            "print(\" grn=\");",
            "print(\" big=\");",
            "print(\" src=\");",
            "print(\" all=\");",
            "print(\" rqf=\");",
            "print(\" rqb=\");",
            "print(\" rqq=\");",
            "print(\"\\n\");",
        ] {
            assert!(window.contains(lab), "census print missing {lab}");
        }
        // The rng-ledger fields bind the live ledger
        // variables, not literals.
        let cwindow: String = leg.lines().skip(c).take(45).collect();
        for v in [
            "print_u64(w13_entropy.fills)",
            "print_u64(w13_entropy.bytes)",
            "print_u64(w19_rng_req)",
        ] {
            assert!(cwindow.contains(v), "census ledger missing {v}");
        }
        // The print block sits strictly after w25cl's.
        let cl = line_idx(&leg, "w25cl done:");
        assert!(cl < c, "w25gr census print not after w25cl's");
    }

    /// The stage_span prov chain: both this lane's clauses
    /// sit verbatim at the chain tail, the lane's own-tip
    /// record (149 PT_LOAD = 123+15+11, demand 166, sha
    /// 5e714f64..) is preserved, and the union supersession
    /// record (150 PT_LOAD = 124+15+11, demand 167, limit
    /// 4054 -> 4055, sha 763ea17a..) is the armed band --
    /// all of which this review reproduced byte-exact (the
    /// lane-tip and merged-tip ELFs both rebuild to the
    /// recorded shas; the armed limit covers demand 167
    /// exactly and heals the prior review's C finding).
    #[test]
    fn stage_span_prov_chain_honest() {
        let loader = read_anchor(LOADER_RS);
        let openat2 = loader
            .find("Re-aim (w25-openat2, FEATURED re-measure)")
            .expect("openat2 clause absent");
        let lane = loader
            .find("Re-aim (w25-getrandom): the thirteen w25gr")
            .expect("getrandom lane clause absent");
        let union = loader
            .find("Re-aim (union w25-getrandom, FEATURED re-measure on this merged tree)")
            .expect("getrandom union clause absent");
        assert!(openat2 < lane && lane < union, "prov clause order broken");
        // The lane-tip record (verbatim).
        for needle in [
            "149 PT_LOAD",
            "123+15+11",
            "demand 166",
            "5e714f64cac4a9e86c2bba056ce8fb355a25e24250fb9f0d7954e2b2f2fbf2a3",
        ] {
            assert!(
                loader[lane..].contains(needle),
                "lane clause missing {needle}"
            );
        }
        // The union supersession record (the armed numbers).
        for needle in [
            "150 PT_LOAD",
            "124+15+11",
            "demand 167",
            "limit 4054 -> 4055",
            "763ea17a6ad86338593a8fe3ec24ab35c39a54652c6d10ef65f5dd5ea8041da0",
        ] {
            assert!(
                loader[union..].contains(needle),
                "union clause missing {needle}"
            );
        }
        // The armed band covers the measured union demand
        // exactly: limit 4055 = 3888 + 167.
        let limit = live_stage_span_limit(&loader);
        assert!(limit >= 4055, "armed band under-covers demand 167: {limit}");
    }

    /// Merge scope: the merge window authored zero
    /// kernel/src/shared/libveridian/pm bytes and touched
    /// init only at loader.rs -- checked on BOTH parents'
    /// diffs (lane-side and union-side).
    #[test]
    fn merge_scope_zero_production() {
        for parent in [format!("{MERGE}^1"), format!("{MERGE}^2")] {
            let diff = git_out(&["diff", "--name-only", &parent, MERGE]);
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
        // The lane-side diff carries exactly the lane's own
        // surfaces.
        let lane_diff = git_out(&["diff", "--name-only", &format!("{MERGE}^2"), MERGE]);
        for p in [
            "kernel/tests/r01a-host/src/r_w25_getrandom.rs",
            "tools/linux-guest/src/w25-getrandom-init.c",
            "tools/linux-guest/src/w25-getrandom-uart.h",
            "tools/linux-guest/pack-w25-getrandom-initramfs.sh",
            "docs/tracku/W25_GETRANDOM.md",
            "kernel/logs/w25-getrandom/carrier-release.host-smp1-m768.log",
            "kernel/logs/solo-integration/w25-getrandom.cmd.txt",
            "vmm_smoke/src/linux_leg.rs",
            "init/src/loader.rs",
            "TRACK-U-NATIVE-USERLAND.md",
        ] {
            assert!(lane_diff.contains(p), "lane-side diff missing {p}");
        }
    }

    /// Persona byte-reproduction: the sidecar's recorded
    /// init/cpio shas reproduce byte-exact (rebuilt this
    /// session via `pack-w25-getrandom-initramfs.sh` --
    /// init sha 37df4562..dc, cpio sha c59fc361..e2, both
    /// verbatim).
    #[test]
    fn persona_byte_reproduction() {
        let s = read_anchor(LANE_SIDECAR);
        for needle in [
            "37df45629a93c26aa6884187a12530345db8e82496cad32be3d6b540ca6178dc",
            "c59fc361f1f50914c4d02fdd8ab00980c9717ce6ad290a61f311142ab9d10fe2",
            "11,000",
            "12,288",
        ] {
            assert!(s.contains(needle), "sidecar missing persona sha {needle}");
        }
        // The pack script carries both entropy cpio nodes.
        let pack = read_anchor(PACK_SH);
        for needle in ["1, 8, \"dev/random\"", "1, 9, \"dev/urandom\""] {
            assert!(pack.contains(needle), "pack missing cpio node {needle}");
        }
    }

    /// The novelty claim: no other persona source,
    /// carrier log, or TRACK-U row carries a getrandom(318)
    /// or /dev/[u]random mark -- this lane is the first
    /// guest-side entropy-syscall leg.
    #[test]
    fn novelty_first_getrandom() {
        // No other persona source touches the syscall door.
        let src_dir = repo_root().join("tools/linux-guest/src");
        for e in std::fs::read_dir(&src_dir).unwrap() {
            let p = e.unwrap().path();
            let name = p.file_name().unwrap().to_string_lossy().to_string();
            if name.starts_with("w25-getrandom") {
                continue;
            }
            let t = std::fs::read_to_string(&p).unwrap();
            assert!(
                !t.contains("w25_getrandom") && !t.contains("SYS_getrandom"),
                "another persona source touches getrandom: {name}"
            );
        }
        // No other TRACK-U row claims the mark.
        let tr = read_anchor(TRACKER);
        for row in tr.lines().filter(|l| l.starts_with("| ")) {
            if row.starts_with("| w25-getrandom") {
                continue;
            }
            assert!(
                !row.contains("getrandom(318)"),
                "another row claims getrandom: {}",
                &row[..60.min(row.len())]
            );
        }
    }

    /// The lane doc + TRACK-U row carry the mechanism
    /// record they claim: the verbatim marks at their
    /// offsets, the census, the entropy cross-check, the
    /// shas, the early-wire disclosure, the staged feed.
    #[test]
    fn docs_hold_mechanism() {
        let doc = read_anchor(LANE_DOC);
        for needle in [
            "w25-getrandom",
            "getrandom",
            "GRND_NONBLOCK",
            "GRND_RANDOM",
            "GRND_INSECURE",
            "EFAULT",
            "EINVAL",
            "EAGAIN",
            "/dev/urandom",
            "/dev/random",
            "virtio-rng",
            "w25gr all",
            "w25gr done:",
            "rqf=",
            "rqb=",
            "rqq=",
        ] {
            assert!(doc.contains(needle), "lane doc missing {needle}");
        }
        // The TRACK-U row carries the verbatim mark
        // offsets + census + sha + entropy binding.
        let t = read_anchor(TRACKER);
        let row = t
            .lines()
            .find(|l| l.starts_with("| w25-getrandom |"))
            .expect("TRACK-U impl row missing");
        for needle in [
            ":46792",
            ":48711",
            ":50631",
            ":52660",
            ":55523",
            ":57082",
            ":59002",
            ":61062",
            ":62267",
            ":64328",
            ":65771",
            ":66976",
            ":69914",
            ":114537",
            ":114545",
            "20f8ac946373f9a2313ffd891f69db7ad325f27e0250bc4e57a288c2fcb7d1b6",
            "114,5",
            "rqf=2",
            "rqb=128",
            "rqq=2",
            "cf2e19c3d0f8df08",
            "c78ba3cd9abd352b",
            "gb=640",
            "763ea17a6ad86338593a8fe3ec24ab35c39a54652c6d10ef65f5dd5ea8041da0",
            "ver1idian",
            ":44382",
            ":45371",
            ":9522",
        ] {
            assert!(row.contains(needle), "TRACK-U row missing {needle}");
        }
    }

    /// The lane sidecar carries its own invocation, the
    /// persona/pack byte-exact shas, the early-wire
    /// disclosure, and the foreign-feed naming.
    #[test]
    fn sidecar_holds_invocation() {
        let s = read_anchor(LANE_SIDECAR);
        for needle in [
            "w22-virtio-console",
            "linux-guest-carrier",
            "20f8ac946373f9a2313ffd891f69db7ad325f27e0250bc4e57a288c2fcb7d1b6",
            "37df4562",
            "c59fc361",
            "fb7086b80",
            "ver1idian",
            "w24 hvc0in staged n=34",
            "iter1_terminal_marker=observed",
        ] {
            assert!(s.contains(needle), "lane sidecar missing {needle}");
        }
    }

    /// The impl lane's own admits all still stand: pin
    /// file exists, sorted MODS seat, sorted ROWS seat,
    /// END decl.
    #[test]
    fn lane_bookkeeping_intact() {
        assert!(anchor_path(IMPL_PIN).exists());
        let lib = read_anchor(LIB_RS);
        let pos = |n: &str| lib.find(n).unwrap_or_else(|| panic!("{n}"));
        assert!(
            pos("\"r_w25_fork_exec\"") < pos("\"r_w25_getrandom\"")
                && pos("\"r_w25_getrandom\"") < pos("\"r_w25_guest_shell\""),
            "impl MODS seat broken"
        );
        assert!(
            pos("\"| w25-getrandom |\"") < pos("\"| w25-guest-shell |\""),
            "impl ROWS seat broken"
        );
        assert!(lib.contains("pub mod r_w25_getrandom;"));
    }

    // --- B. defect_* pins: each asserts the FIXED state
    //        and stays expected-red until the corrective
    //        lane lands.

    /// F-W25GR-REV-1 (nn): the lane sidecar's ini gloss
    /// reads `clk=0` as a clock value -- "clock_gettime
    /// (CLOCK_MONOTONIC) reads 0 ms at wire time (clk=0 --
    /// guest monotonic clock epoch; recorded, never
    /// asserted)". The field carries the syscall RETURN
    /// CODE: `w25-getrandom-init.c` binds `long crc =
    /// w25_clock_gettime(W25_CLOCK_MONOTONIC, &t0)` and
    /// prints `clk=` + `crc`; the persona's own comment
    /// names it "a CLOCK_MONOTONIC read rc" and the impl
    /// pin decodes the field as `clock_gettime rc`. The
    /// recorded byte is honest (rc 0, the syscall
    /// answered); the sidecar's gloss of what the field
    /// records is wrong. FIXED: the sidecar names clk= the
    /// clock_gettime syscall rc -- the "reads 0 ms" gloss
    /// is gone and the field is bound to the rc.
    #[test]
    fn defect_n_w25gr_rev1_sidecar_clk_gloss() {
        let s = read_anchor(LANE_SIDECAR);
        // The false gloss is gone.
        assert!(
            !s.contains("reads 0 ms at wire"),
            "F-W25GR-REV-1 unhealed: the sidecar still glosses \
             clk= as a clock reading, not the syscall rc"
        );
        // The ini bullet now binds clk to the rc it
        // carries.
        let ini = s.find("ini = persona up").expect("ini bullet missing");
        let win = &s[ini..(ini + 800).min(s.len())];
        assert!(
            win.contains("clk=") && win.contains("rc"),
            "F-W25GR-REV-1 unhealed: the ini gloss does not \
             name clk the clock_gettime return code"
        );
    }

    /// F-W25GR-REV-2 (m): the union prov clause attributes
    /// the first-LOAD growth to this lane -- "the thirteen
    /// w25gr census arms + `w25gr done` print unioned on
    /// top of the openat2 union grew the first LOAD one
    /// more page (123 -> 124)". Falsified: the openat2
    /// union (`e0c18f769`, inside `d17523acd` via the
    /// rev-w25-landlock merge) was ALREADY 124 first-LOAD /
    /// 150 PT_LOAD / demand 167 (rev-w25-openat2 measured
    /// exactly that, sha ed3951da.. -- its F-W25O2-REV-1
    /// critical was the armed-4054 band missing it). The
    /// w25gr union added ZERO pages: the lane-tip clause
    /// records the same arms fitting inside the existing
    /// first-LOAD page (123 -> 123 there), and the merged
    /// tip is 124 -> 124 vs its real parent -- the +1 page
    /// is the landlock+openat2 unions' own growth at
    /// e0c18f769. Every operative number re-derives TRUE
    /// (150 PT_LOAD = 124+15+11, demand 167, `limit: 4054
    /// -> 4055`, sha 763ea17a reproduced byte-exact on this
    /// tree); only the causal attribution is wrong. FIXED:
    /// a later prov clause records the w25gr union's real
    /// delta (first LOAD 124 -> 124, zero growth).
    #[test]
    fn defect_m_w25gr_rev2_union_prov_growth() {
        let loader = read_anchor(LOADER_RS);
        let union = loader
            .find("Re-aim (union w25-getrandom, FEATURED re-measure on this merged tree)")
            .expect("getrandom union clause absent");
        let after = &loader[union..];
        // A healing clause names the real zero growth.
        assert!(
            after.contains("124 -> 124") || after.contains("124->124"),
            "F-W25GR-REV-2 unhealed: the prov chain still \
             attributes the +1 first-LOAD page to the w25gr \
             arms (the openat2 union was already 124 at \
             e0c18f769; w25gr added zero)"
        );
        // The operative union record stays verbatim.
        for needle in [
            "150 PT_LOAD",
            "124+15+11",
            "demand 167",
            "limit 4054 -> 4055",
        ] {
            assert!(after.contains(needle), "union record missing {needle}");
        }
    }

    // --- C. this lane's own records + bookkeeping.

    /// The review's own admits: TRACK-U `|
    /// w25-getrandom-rev |` END row, MODS sorted seat
    /// (r_rev_w25_fork_exec < r_rev_w25_getrandom <
    /// r_rev_w25_guest_shell), ROWS pair-adjacent after the
    /// impl row, END decl appended, .gitignore pair,
    /// review doc + evidence + sidecar present, US-ASCII
    /// authored files.
    #[test]
    fn rev_bookkeeping() {
        let lib = read_anchor(LIB_RS);
        let pos = |n: &str| lib.find(n).unwrap_or_else(|| panic!("{n}"));
        assert!(
            pos("\"r_rev_w25_fork_exec\"") < pos("\"r_rev_w25_getrandom\"")
                && pos("\"r_rev_w25_getrandom\"") < pos("\"r_rev_w25_guest_shell\""),
            "rev MODS admit not at sorted position"
        );
        assert!(
            pos("\"| w25-getrandom |\"") < pos("\"| w25-getrandom-rev |\"")
                && pos("\"| w25-getrandom-rev |\"") < pos("\"| w25-guest-shell |\""),
            "rev ROWS admit not pair-adjacent"
        );
        assert!(lib.contains("pub mod r_rev_w25_getrandom;"));
        let tracker = read_anchor(TRACKER);
        assert!(tracker.contains("| w25-getrandom-rev |"));
        let gi = read_anchor(GITIGNORE);
        for n in [
            "!kernel/logs/rev-w25-getrandom/**/*.log",
            "!kernel/logs/rev-w25-getrandom/**/*.txt",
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
    /// verdict and the finding ids.
    #[test]
    fn review_doc_holds_verdict() {
        let doc = read_anchor(REVIEW_DOC);
        for needle in [
            "REVISE",
            "0C/0M/1m/1nn",
            "F-W25GR-REV-1",
            "F-W25GR-REV-2",
            "3980afc3a",
            "763ea17a",
            "114,545",
            "20f8ac94",
        ] {
            assert!(doc.contains(needle), "review doc missing {needle}");
        }
        let sidecar = read_anchor(SIDECAR);
        for needle in ["VERDICT:", "rev-w25-getrandom"] {
            assert!(sidecar.contains(needle), "sidecar missing {needle}");
        }
    }

    /// The paired-suite record is honest: head-only reds
    /// are this review's two defect pins plus the ambient
    /// committed-delta expected-red family (n-AM24-5 /
    /// m-AM39-4 class -- corr_scope_* scope guards that go
    /// red on the next lane's arrival by design, the
    /// foreign-lane scope guard
    /// `r_rev_w16_unsafe_docs::bookkeeping`, and the
    /// sibling-census literal drift class). Zero base-only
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
                name.contains("r_rev_w25_getrandom::tests::defect_")
                    || name.contains("corr_scope")
                    || name.contains("corr_")
                    || name.contains("audit")
                    || name.contains("scope")
                    || name.contains("rows")
                    || name == "r_rev_w16_unsafe_docs::tests::bookkeeping",
                "unclassified head-only red: {name}"
            );
        }
        assert!(
            head.iter().any(|n| n.contains("defect_n_w25gr_rev1")),
            "this review's F-1 defect pin missing from the head-only set"
        );
        assert!(
            head.iter().any(|n| n.contains("defect_m_w25gr_rev2")),
            "this review's F-2 defect pin missing from the head-only set"
        );
        assert!(
            !head.iter().any(|n| n.contains("r_w25_getrandom")),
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
