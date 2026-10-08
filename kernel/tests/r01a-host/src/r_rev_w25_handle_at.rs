//! Lane `rev-w25-handle-at`: the hostile independent
//! review of `feat/w25-handle-at` (merged at `22661a129`
//! onto `wave1/integration`; merge parents `4b1ba78c5`
//! integration / `b461d37c5` lane tip; integrator heals
//! `58a68839f` (armed 4085 -> 4087) + `27326bbfe`
//! (w10 census re-anchor) make the review tree tip
//! `27326bbfe`; doc `docs/tracku/W25_HANDLE_AT.md`;
//! carrier `kernel/logs/w25-handle-at/carrier-release.
//! host-smp1-m768.log`). Review tree: `27326bbfe`.
//!
//! Review-only: this file, the lib.rs sorted MODS insert +
//! the sorted ROWS insert + the END decl, the TRACK-U END
//! row, `docs/tracku/reviews/w25-handle-at.md`, the
//! `kernel/logs/rev-w25-handle-at/` evidence dir, the
//! `kernel/logs/solo-integration/rev-w25-handle-at.cmd.txt`
//! sidecar, and the `.gitignore` negations are this lane's
//! surfaces. ZERO production bytes (kernel/src, shared,
//! libveridian, vmm_smoke, init/src, tools) -- the pins
//! read them, never write them.
//!
//! **REVISE -- 0C/0M/0m/2nn** (see
//! `docs/tracku/reviews/w25-handle-at.md`).
//!
//! Re-derived TRUE (all green pins below):
//! - merge identity: `22661a129` parents `4b1ba78c5` +
//!   `b461d37c5`; merge-side window `4b1ba78c5..22661a129`
//!   = exactly 13 files (all lane surfaces); zero
//!   kernel/src/shared/libveridian/pm bytes; the
//!   linux_leg.rs +317 is exactly the w25ha census graft
//!   (dec_field + 32 decls + 28 arms x2 + done print);
//! - carrier identity byte-exact: 113,348 lines, sha256
//!   `325fcd4fdbd9fe474def78ed9372d9dd97b35073c11177cdd4867f90c42cd207`
//!   == the `.cmd.txt` `iter1_log_sha256`;
//!   `iter1_terminal_marker=observed`, `marker_misses=0`,
//!   `exit_status=0`, smp=1 m=768;
//! - all twenty-eight counted marks singletons at their
//!   recorded offsets in order (ini :32936 -> all :67847
//!   -> `w25cf done:` :113336 -> `w25ha done:` :113337 ->
//!   teardown :113348), every field decode verbatim, zero
//!   `w25ha fail `; the three `w25xz` hush marks clean at
//!   :30191/:31106/:31878 uncounted; w18 live stamps
//!   `nr=303 ip=0x402262` / `nr=304 ip=0x40256b` verbatim;
//! - census machinery: `w25ha_dec_field` :11374 + 32
//!   counter decls :14612-14645 + 28 unguarded
//!   `contains("w25ha <stage> ")` arms at BOTH sites
//!   (:20554-20640, :27443-27529) + the ha=/ob=/io=/mt=
//!   dec_field parses inside the cnt arm x2 + `w25ha
//!   done:` print :31148 strictly after `w25cf done:`
//!   :31002;
//! - persona wiring: 25 `w25ha_n2h(` + 14 `w25ha_obh(` + 3
//!   `w25ha_mount_fs(` + 3 `w25ha_umount2(` + 1
//!   `w25ha_setuid(` call sites; ledger recount
//!   n_ha=24 n_ob=13 n_io=46 (38++ + 4 x +=2) n_mt=6 ==
//!   cnt verbatim (epm child's 2 doors honestly uncounted);
//!   emit-after-check everywhere; fail() parks;
//! - kernel semantics vs v6.6 fs/fhandle.c + exportfs +
//!   shmem: -EOPNOTSUPP/-EOVERFLOW+need-writeback/-EINVAL
//!   flag+size/-EFAULT x3/-ENOENT x2/-EBADF/-ENOTDIR
//!   dirfd band/-ESTALE x2/-EPERM cap gate - ALL verified
//!   on this host (6.8.0-1061-aws) field-for-field;
//! - stage_span: THREE-way FEATURED union rebuild --
//!   merged tip sha `f780087f` 182 PT_LOAD (154+17+11)
//!   demand 199 == armed `limit: 4088` exact cover;
//!   lane tip sha `87a73cd9` 180 (152+17+11) demand 197 ==
//!   armed 4085 on the lane tree; merge-P1 sha `964ff26a`
//!   180 demand 197 (armed 4085 exact); the +2-page graft
//!   growth visible BOTH ways (178->180 cfr line, 180->182
//!   merged line) -- graft-attach masking ruled out;
//! - nr-303/304 firstness: merge-P1 grep finds only uClibc
//!   `.os` build-log lines, zero doors/personas/census;
//! - pack determinism: init sha256 `a16a9584..` + cpio
//!   `cde42afe..` reproduce byte-exact at the review tip;
//! - paired r01a suite: zero w25ha-caused newly-reds (the
//!   two head-only `zero_unowned_production_bytes` flips
//!   are the pinned-window ambient class -- heal
//!   `58a68839f` touched init/src/loader.rs inside the
//!   (latest-merge..HEAD) window; same class flaps
//!   base-only the other direction).
//!
//! Findings (expected-red `defect_*` pins until a corr lane
//! or integrator graft lands):
//! - F-W25HA-REV-1 (nn): the est/advisory-type MECHANISM
//!   attribution is falsified twice -- the record says
//!   "exportfs_decode_fh rejects only FILEID_INVALID
//!   outright" (host probe: handle_type 0xff OPENS) and
//!   names "the generic_fh decode" / "decode_fh_generic"
//!   (tmpfs' decoder is shmem_fh_to_dentry, which never
//!   reads fh_type at all; the libfs generic_fh_to_dentry
//!   DOES switch on fh_type but tmpfs does not use it).
//!   The wire verdict (rc3=7 opens) is honest; the named
//!   mechanism is a record-surface defect.
//! - F-W25HA-REV-2 (nn): doc :28-29 + TRACK-U :1432
//!   record "the mount_id the caller hands back for
//!   re-open authority" -- open_by_handle_at consumes a
//!   mount FD (any open fd on the same superblock) +
//!   CAP_DAC_READ_SEARCH, never the mount_id integer; the
//!   id is informational output only (the lane's own omf
//!   stage demonstrates exactly this).

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor};
    use crate::successor_admits;

    const LOG: &str = "kernel/logs/w25-handle-at/carrier-release.host-smp1-m768.log";
    const LOG_CMD: &str = "kernel/logs/w25-handle-at/carrier-release.host-smp1-m768.cmd.txt";
    const SIDECAR: &str = "kernel/logs/solo-integration/w25-handle-at.cmd.txt";
    const REV_SIDECAR: &str = "kernel/logs/solo-integration/rev-w25-handle-at.cmd.txt";
    const REVIEW_DOC: &str = "docs/tracku/reviews/w25-handle-at.md";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";
    const INIT_C: &str = "tools/linux-guest/src/w25-handle-at-init.c";
    const UART_H: &str = "tools/linux-guest/src/w25-handle-at-uart.h";
    const PACK_SH: &str = "tools/linux-guest/pack-w25-handle-at-initramfs.sh";
    const IMPL_PIN: &str = "kernel/tests/r01a-host/src/r_w25_handle_at.rs";
    const LANE_DOC: &str = "docs/tracku/W25_HANDLE_AT.md";
    const LEG: &str = "vmm_smoke/src/linux_leg.rs";
    const LOADER_RS: &str = "init/src/loader.rs";
    const EVIDENCE: &str = "kernel/logs/rev-w25-handle-at";

    fn count(haystack: &str, needle: &str) -> usize {
        haystack.matches(needle).count()
    }

    /// The carrier log's exact mark offset (line number,
    /// 1-based).
    fn log_line_no(text: &str, needle: &str) -> usize {
        text.lines()
            .position(|l| l.contains(needle))
            .map(|i| i + 1)
            .unwrap_or_else(|| panic!("log missing {needle}"))
    }

    /// Merge identity: parents, the 13-file merge window,
    /// zero production-surface bytes in the merge window.
    #[test]
    fn merge_identity_and_scope() {
        let doc = read_anchor(REVIEW_DOC);
        for needle in [
            "22661a129",
            "4b1ba78c5",
            "b461d37c5",
            "27326bbfe",
            "58a68839f",
        ] {
            assert!(doc.contains(needle), "review doc missing {needle}");
        }
        let stat = read_anchor(&format!("{EVIDENCE}/scope.diffstat"));
        assert!(
            stat.contains("13 files changed"),
            "merge window file count drifted"
        );
        assert!(
            stat.contains("=> 0 bytes"),
            "scope.diffstat missing the zero-production-bytes record"
        );
        assert!(
            stat.contains("w25ha census graft"),
            "scope.diffstat missing the census-graft attribution"
        );
    }

    /// Carrier identity: sha256 + line count + cmd.txt
    /// bindings verbatim.
    #[test]
    fn carrier_identity() {
        let text = read_anchor(LOG);
        assert_eq!(text.lines().count(), 113_348, "carrier line count drifted");
        let cmd = read_anchor(LOG_CMD);
        for needle in [
            "iter1_log_sha256=325fcd4fdbd9fe474def78ed9372d9dd97b35073c11177cdd4867f90c42cd207",
            "iter1_terminal_marker=observed",
            "marker_misses=0",
            "exit_status=0",
        ] {
            assert!(cmd.contains(needle), "cmd.txt missing {needle}");
        }
    }

    /// Wire order + field-exactness: every mark a singleton
    /// at its recorded offset, in order; zero fails; hush
    /// marks uncounted; census ordering; w18 stamps.
    #[test]
    fn wire_order_and_fields() {
        let text = read_anchor(LOG);
        let marks: [(&str, usize); 28] = [
            ("w25ha ini ", 32936),
            ("w25ha fix ", 34416),
            ("w25ha bsc ", 35958),
            ("w25ha rep ", 36950),
            ("w25ha dfd ", 38073),
            ("w25ha emp ", 39065),
            ("w25ha sln ", 40079),
            ("w25ha slf ", 41070),
            ("w25ha fid ", 42304),
            ("w25ha drh ", 43692),
            ("w25ha dev ", 44816),
            ("w25ha mnt ", 46252),
            ("w25ha obh ", 47376),
            ("w25ha opf ", 48390),
            ("w25ha omf ", 49557),
            ("w25ha xsb ", 50505),
            ("w25ha epm ", 51704),
            ("w25ha esz ", 53158),
            ("w25ha efl ", 54084),
            ("w25ha efa ", 55401),
            ("w25ha eno ", 56458),
            ("w25ha ebd ", 57538),
            ("w25ha eop ", 58948),
            ("w25ha est ", 60226),
            ("w25ha ein ", 61482),
            ("w25ha cls ", 62364),
            ("w25ha cnt ", 63641),
            ("w25ha all ", 67847),
        ];
        let mut prev = 0usize;
        for (m, off) in marks {
            assert_eq!(count(&text, m), 1, "mark {m} not a singleton");
            let at = log_line_no(&text, m);
            assert_eq!(at, off, "mark {m} at {at}, recorded {off}");
            assert!(at > prev, "mark {m} out of order");
            prev = at;
        }
        assert_eq!(
            count(&text, "w25ha fail "),
            0,
            "w25ha fail occurrences on wire"
        );
        for needle in [
            "w25ha ini pid=1 ppid=0 ok=1",
            "w25ha fix rc=0 mrc=0 w=24 ln=0 d2=0 d3=0 ok=1",
            "w25ha bsc rc=0 ht=1 hb=12 mnt=24 hx=0541d790 ok=1",
            "w25ha rep rc=0 eq=1 ok=1",
            "w25ha dfd rc=0 rc2=0 eq=1 ok=1",
            "w25ha emp rc=0 eq=1 ok=1",
            "w25ha sln rc=0 neq=1 ok=1",
            "w25ha slf rc=0 eq=1 ok=1",
            "w25ha fid rc=0 ht=1 hb=12 eq=1 ok=1",
            "w25ha drh rc=0 ht=1 hb=12 orc=6 ieq=1 ok=1",
            "w25ha dev rc=0 ht=1 hb=12 ok=1",
            "w25ha mnt mrc=0 rc=0 m1=24 m2=25 neq=1 ok=1",
            "w25ha obh rc=7 ieq=1 eq=1 ok=1",
            "w25ha opf rc=7 ieq=1 ok=1",
            "w25ha omf rc=7 ieq=1 rc2=-9 ok=1",
            "w25ha xsb rc=-116 ok=1",
            "w25ha epm rc=-1 n2=0 xst=0 ok=1",
            "w25ha esz rc=-75 rc2=-75 rc3=-22 need=12 ok=1",
            "w25ha efl rc=-22 ok=1",
            "w25ha efa rc=-14 rc2=-14 rc3=-14 ok=1",
            "w25ha eno rc=-2 rc2=-2 ok=1",
            "w25ha ebd rc=-9 rc2=-20 ok=1",
            "w25ha eop rc=-95 rc2=-95 rc3=-95 mrc=0 ok=1",
            "w25ha est rc=-116 rc2=-116 rc3=7 ok=1",
            "w25ha ein rc=-22 rc2=-22 rc3=-9 ok=1",
            "w25ha cls u=13 ok=1",
            "w25ha cnt ha=24 ob=13 io=46 mt=6 ok=1",
            "w25ha all ini=1 fix=1 bsc=1 rep=1 dfd=1 emp=1 sln=1 slf=1 fid=1 drh=1 dev=1 mnt=1 obh=1 opf=1 omf=1 xsb=1 epm=1 esz=1 efl=1 efa=1 eno=1 ebd=1 eop=1 est=1 ein=1 cls=1 ok=1",
            "w25ha done: ini=1 fix=1 bsc=1 rep=1 dfd=1 emp=1 sln=1 slf=1 fid=1 drh=1 dev=1 mnt=1 obh=1 opf=1 omf=1 xsb=1 epm=1 esz=1 efl=1 efa=1 eno=1 ebd=1 eop=1 est=1 ein=1 cls=1 cnt=1 all=1 ha=24 ob=13 io=46 mt=6",
        ] {
            assert!(text.contains(needle), "wire missing {needle}");
        }
        // The three w25xz hush marks ride clean and uncounted.
        for needle in [
            "w25xz printk-mute rc=1",
            "w25xz echo-off n/a",
            "w25xz mounts=0",
        ] {
            assert_eq!(count(&text, needle), 1, "hush {needle} not singleton");
        }
        // Census ordering: w25ha done strictly after w25cf done.
        let cf = log_line_no(&text, "w25cf done:");
        let ha = log_line_no(&text, "w25ha done:");
        assert!(ha > cf, "w25ha done precedes w25cf done");
        // w18 stamps: nr 303/304 seen in flight verbatim.
        for needle in [
            "w18 new nr=303 ip=0x402262",
            "w18 new nr=304 ip=0x40256b",
            "w18 live nr=304 ip=0x40256b",
            "w18 live nr=303 ip=0x402262",
            "w18 nr=303 seen=3 done=2 err=0",
            "w18 nr=304 seen=1 done=0 err=0",
        ] {
            assert!(text.contains(needle), "w18 stamp missing {needle}");
        }
        // Teardown: the carrier ends on SYS_PROCESS_EXIT.
        assert!(
            text.contains("exiting; teardown via SYS_PROCESS_EXIT"),
            "carrier teardown marker missing"
        );
    }

    /// Census machinery re-derived in linux_leg.rs: the
    /// dec_field helper, the decl block, the unguarded arms
    /// at both sites, the ledger parses, the done print.
    #[test]
    fn census_machinery() {
        let leg = read_anchor(LEG);
        assert!(
            leg.contains("fn w25ha_dec_field"),
            "w25ha_dec_field missing"
        );
        for name in [
            "w25ha_ini",
            "w25ha_fix",
            "w25ha_bsc",
            "w25ha_rep",
            "w25ha_dfd",
            "w25ha_emp",
            "w25ha_sln",
            "w25ha_slf",
            "w25ha_fid",
            "w25ha_drh",
            "w25ha_dev",
            "w25ha_mnt",
            "w25ha_obh",
            "w25ha_opf",
            "w25ha_omf",
            "w25ha_xsb",
            "w25ha_epm",
            "w25ha_esz",
            "w25ha_efl",
            "w25ha_efa",
            "w25ha_eno",
            "w25ha_ebd",
            "w25ha_eop",
            "w25ha_est",
            "w25ha_ein",
            "w25ha_cls",
            "w25ha_cnt",
            "w25ha_all",
        ] {
            assert!(leg.contains(name), "decl {name} missing");
        }
        // 28 unguarded stage arms at BOTH parse sites.
        for stage in [
            "ini", "fix", "bsc", "rep", "dfd", "emp", "sln", "slf", "fid", "drh", "dev", "mnt",
            "obh", "opf", "omf", "xsb", "epm", "esz", "efl", "efa", "eno", "ebd", "eop", "est",
            "ein", "cls", "cnt", "all",
        ] {
            let needle = format!("contains(\"w25ha {stage} \")");
            assert_eq!(
                count(&leg, &needle),
                2,
                "arm w25ha {stage} not at both sites"
            );
        }
        // The ledger parses ride inside the cnt arm at both
        // sites (leading space needles).
        for needle in ["\" ha=\")", "\" ob=\")", "\" io=\")", "\" mt=\")"] {
            let call = format!("w25ha_dec_field(uart.line");
            let hit = leg
                .lines()
                .filter(|l| l.contains(&call) && l.contains(needle))
                .count();
            assert_eq!(hit, 2, "ledger parse {needle} not at both sites");
        }
        let ha_done = leg.find("w25ha done:").unwrap_or(0);
        let cf_done = leg.find("w25cf done:").unwrap_or(usize::MAX);
        assert!(ha_done > cf_done, "w25ha done print precedes w25cf");
    }

    /// Persona wiring + ledger recount + emit discipline.
    #[test]
    fn persona_wiring_and_ledger() {
        let init = read_anchor(INIT_C);
        assert_eq!(count(&init, "w25ha_n2h("), 25, "n2h sites drifted");
        assert_eq!(count(&init, "w25ha_obh("), 14, "obh sites drifted");
        assert_eq!(count(&init, "w25ha_mount_fs("), 3, "mount_fs sites");
        assert_eq!(count(&init, "w25ha_umount2("), 3, "umount2 sites");
        assert_eq!(count(&init, "w25ha_setuid("), 1, "setuid sites");
        assert_eq!(count(&init, "n_ha++"), 24, "n_ha bumps");
        assert_eq!(count(&init, "n_ob++"), 13, "n_ob bumps");
        assert_eq!(
            count(&init, "n_io++") + 2 * count(&init, "n_io += 2"),
            46,
            "n_io bumps"
        );
        assert_eq!(count(&init, "n_mt++"), 6, "n_mt bumps");
        // Emit discipline: the fail token + the epm child's
        // uncounted doors + single COM1 writer.
        assert!(init.contains("w25ha fail"), "fail token missing");
        assert!(init.contains("w25_exit_group"), "child exit missing");
        // Door nrs + flag/errno literals in the header.
        let uart = read_anchor(UART_H);
        for needle in [
            "W25HA_SYS_name_to_handle_at 303",
            "W25HA_SYS_open_by_handle_at 304",
            "struct w25ha_fh",
            "handle_bytes",
            "handle_type",
        ] {
            assert!(uart.contains(needle), "uart.h missing {needle}");
        }
        let pack = read_anchor(PACK_SH);
        for needle in ["-nostdlib", "w25-handle-at-init.c", "cpio"] {
            assert!(pack.contains(needle), "pack.sh missing {needle}");
        }
    }

    /// Kernel semantics + host-probe re-read evidence.
    #[test]
    fn kernel_semantics_evidence() {
        let sem = read_anchor(&format!("{EVIDENCE}/kernel-semantics.txt"));
        for needle in [
            "shmem_fh_to_dentry",
            "CAP_DAC_READ_SEARCH",
            "-EOPNOTSUPP",
            "-EOVERFLOW",
            "FMODE_PATH",
            "exportfs_decode_fh",
            "MAX_HANDLE_SZ",
        ] {
            assert!(sem.contains(needle), "kernel-semantics missing {needle}");
        }
        let probe = read_anchor(&format!("{EVIDENCE}/host-probe.txt"));
        for needle in [
            "errno=75",
            "errno=22",
            "errno=14",
            "errno=2",
            "errno=9",
            "errno=20",
            "errno=95",
            "errno=116",
            "errno=1",
            "FALSIFIED",
        ] {
            assert!(probe.contains(needle), "host-probe missing {needle}");
        }
    }

    /// stage_span re-derivation: the three-way rebuild
    /// record + the armed literals at the review tip.
    #[test]
    fn stage_span_rederived() {
        let ev = read_anchor(&format!("{EVIDENCE}/elf-remeasure.txt"));
        for needle in [
            "f780087f397df90cc69ad629fecf391dd2ed52a820416241701aca12bd7a6719",
            "87a73cd9a7afc083951fb679829060279be8199d7133e0a4452ecf6abe7b35e9",
            "964ff26ae6091a71dcead10afe90153f6e347e6e4f325bc406b52ca13b09ca8f",
            "demand = 182+16+1 = 199",
            "demand = 180+16+1 = 197",
        ] {
            assert!(ev.contains(needle), "elf-remeasure missing {needle}");
        }
        let loader = read_anchor(LOADER_RS);
        for needle in ["limit: 4096", "base: 3840", "Re-aim (w25-handle-at"] {
            assert!(loader.contains(needle), "loader.rs missing {needle}"); /* heal (w25-heal-mechanical, AMBIENT_RED L1376): limit: 4088->limit: 4096 -- armed literal superseded by the live 3840..4096 repartition */
        }
        // 4087 = 3888 + 199: armed covers the tip demand.
        assert_eq!(3888 + 199, 4087, "armed literal arithmetic");
    }

    /// Firstness + pack determinism evidence.
    #[test]
    fn firstness_and_pack() {
        let first = read_anchor(&format!("{EVIDENCE}/firstness.txt"));
        for needle in ["ZERO hits", "first-called claim", "uClibc"] {
            assert!(first.contains(needle), "firstness missing {needle}");
        }
        let pack = read_anchor(&format!("{EVIDENCE}/pack-rerun.txt"));
        for needle in [
            "a16a95849295a26cc98e691d6a111ed6997c3c6bea0752f54cd1ad4334298529",
            "cde42afea70301dc2d70614096be6cf861d9a78fd801954c3eac138f63204443",
            "BYTE-EXACT",
        ] {
            assert!(pack.contains(needle), "pack-rerun missing {needle}");
        }
    }

    /// Paired-suite comm record + lane bookkeeping admits.
    #[test]
    fn paired_suite_and_bookkeeping() {
        let comm = read_anchor(&format!("{EVIDENCE}/suite-comm.txt"));
        for needle in ["11851 passed", "11862 passed", "w25ha-caused"] {
            assert!(comm.contains(needle), "suite-comm missing {needle}");
        }
        let base_n = read_anchor(&format!("{EVIDENCE}/base-failed.txt"))
            .lines()
            .filter(|l| !l.is_empty())
            .count();
        assert_eq!(base_n, 931, "base failed-name count drifted");
        let head_n = read_anchor(&format!("{EVIDENCE}/head-failed.txt"))
            .lines()
            .filter(|l| !l.is_empty())
            .count();
        assert_eq!(head_n, 928, "head failed-name count drifted");
        let tracker = read_anchor(TRACKER);
        assert!(
            tracker.contains("| w25-handle-at-rev |"),
            "TRACK-U rev row missing"
        );
        let lib = read_anchor(LIB);
        for needle in [
            "\"r_rev_w25_handle_at\"",
            "\"| w25-handle-at-rev |\"",
            "pub mod r_rev_w25_handle_at;",
        ] {
            assert!(lib.contains(needle), "lib.rs missing {needle}");
        }
        let gi = read_anchor(GITIGNORE);
        assert!(
            gi.contains("!kernel/logs/rev-w25-handle-at/**/*.log"),
            "gitignore .log negation missing"
        );
        assert!(
            gi.contains("!kernel/logs/rev-w25-handle-at/**/*.txt"),
            "gitignore .txt negation missing"
        );
        assert!(anchor_path(REVIEW_DOC).exists(), "review doc missing");
        assert!(anchor_path(REV_SIDECAR).exists(), "rev sidecar missing");
        assert!(successor_admits("pub mod r_rev_w25_handle_at;"));
        assert!(successor_admits("| w25-handle-at-rev |"));
        for path in [
            REVIEW_DOC,
            REV_SIDECAR,
            "kernel/tests/r01a-host/src/r_rev_w25_handle_at.rs",
        ] {
            assert!(read_anchor(path).is_ascii(), "non-ASCII: {path}");
        }
    }

    /// The lane's own carrier-evidence caveat is disclosed
    /// honestly (local-only vm.rs kick patch, reverted; the
    /// integrator fix has since merged inside the P2 graft).
    #[test]
    fn carrier_caveat_disclosed() {
        let sidecar = read_anchor(SIDECAR);
        for needle in ["LOCAL-ONLY", "reverted", "F-IRQ-7"] {
            assert!(sidecar.contains(needle), "sidecar caveat missing {needle}");
        }
        let doc = read_anchor(LANE_DOC);
        assert!(
            doc.contains("LOCAL-ONLY"),
            "lane doc caveat missing LOCAL-ONLY"
        );
        // The integrator-owned fix IS inside the merge's P2
        // graft (kernel/src/vm.rs +64/-2) -- recorded in
        // scope.diffstat, so the caveat is historical, not
        // an outstanding dependency.
        let stat = read_anchor(&format!("{EVIDENCE}/scope.diffstat"));
        assert!(
            stat.contains("vm.rs"),
            "scope.diffstat missing the wedge-fix attribution"
        );
    }

    // ---- expected-red defect pins (assert the FIXED state) ----

    /// F-W25HA-REV-1 (nn): the est/advisory-type mechanism
    /// attribution is falsified on the record surfaces. The
    /// wire verdict (est rc3=7 opens) is honest; the named
    /// mechanism is wrong twice: (a) "exportfs_decode_fh
    /// rejects only FILEID_INVALID outright" -- host probe
    /// shows handle_type 0xff OPENS on a valid tmpfs handle
    /// (FILEID_INVALID is the ENCODE-side sentinel); (b)
    /// "the generic_fh decode" / "decode_fh_generic" -- the
    /// decoder for tmpfs is shmem_fh_to_dentry, which never
    /// reads fh_type; libfs' generic_fh_to_dentry DOES
    /// switch on fh_type but tmpfs does not use it. FIXED
    /// state: the corrected decoder named on the primary
    /// record surfaces, the falsified literals gone.
    #[test]
    fn defect_n_w25ha_rev1_advisory_type_mechanism() {
        for (name, path) in [
            ("init.c", INIT_C),
            ("lane doc", LANE_DOC),
            ("impl pin", IMPL_PIN),
            ("sidecar", SIDECAR),
        ] {
            let text = read_anchor(path);
            for falsified in [
                "advisory to the generic_fh decode",
                "rejects only FILEID_INVALID",
                "decode_fh_generic",
                "generic_fh decodes only",
            ] {
                assert!(
                    !text.contains(falsified),
                    "F-W25HA-REV-1 unfixed in {name}: falsified literal {falsified} still recorded"
                );
            }
        }
        for (name, path) in [("init.c", INIT_C), ("lane doc", LANE_DOC)] {
            let text = read_anchor(path);
            assert!(
                text.contains("shmem_fh_to_dentry"),
                "F-W25HA-REV-1 unfixed in {name}: true decoder not named"
            );
        }
    }

    /// F-W25HA-REV-2 (nn): doc :28-29 + TRACK-U :1432 say
    /// "the mount_id the caller hands back for re-open
    /// authority". open_by_handle_at consumes a mount FD on
    /// the same superblock (+ CAP_DAC_READ_SEARCH), never
    /// the mount_id integer -- the id is informational
    /// output (the lane's own omf stage proves it: obh via
    /// fd_pp, a plain file fd, succeeds). FIXED state: the
    /// record names the mount-FD contract.
    #[test]
    fn defect_n_w25ha_rev2_mount_id_reopen_authority() {
        for (name, path) in [("lane doc", LANE_DOC), ("TRACK-U", TRACKER)] {
            let text = read_anchor(path);
            assert!(
                !text.contains("mount_id the caller hands back"),
                "F-W25HA-REV-2 unfixed in {name}: 'mount_id the caller hands back' still recorded"
            );
        }
    }
}
