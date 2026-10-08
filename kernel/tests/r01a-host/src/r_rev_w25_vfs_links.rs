//! Lane `rev-w25-vfs-links`: the hostile independent review of
//! `feat/w25-vfs-links` (merged at `11ce31cea` onto
//! `wave1/integration`; merge parents `eadddc2b6` integration /
//! `741228371` lane tip; lane-authored window
//! `14ad0290b..741228371` (content `b51618dcd` + unions
//! `d4f3ca589` + `741228371`); doc `docs/tracku/W25_VFS_LINKS.md`;
//! carrier
//! `kernel/logs/w25-vfs-links/carrier-release.host-smp1-m768.log`).
//!
//! Review-only: this file, the lib.rs sorted MODS insert + the
//! pair-adjacent ROWS insert + the END decl, the TRACK-U END row,
//! `docs/tracku/reviews/w25-vfs-links.md`, the
//! `kernel/logs/rev-w25-vfs-links/` evidence dir, the
//! `kernel/logs/solo-integration/rev-w25-vfs-links.cmd.txt`
//! sidecar, and the `.gitignore` negations are this lane's
//! surfaces. ZERO production bytes (kernel/src, shared,
//! libveridian, vmm_smoke, init/src, tools) -- the pins read
//! them, never write them.
//!
//! **REVISE -- 0C/1M/0m/5nn** (see
//! `docs/tracku/reviews/w25-vfs-links.md`).
//!
//! Re-derived TRUE (all green pins below):
//! - merge identity: `11ce31cea` is the w25-vfs-links merge
//!   (parents `eadddc2b6` + `741228371`); both windows touch
//!   zero kernel/src/shared/libveridian bytes; the merge-side
//!   window `eadddc2b6..11ce31cea` adds exactly the seventeen
//!   sanctioned files (identical to the lane-authored set --
//!   the integrator's graft touched only the loader mega-line);
//! - carrier identity byte-exact: the committed log is 119,747
//!   lines, sha256
//!   `ecf2790e86076ef44893eb68601ef3fad3c40092b598d3b721e5ba05a0af659f`,
//!   identical to the `.cmd.txt`'s own `iter1_log_sha256`;
//!   terminal marker is the last line (:119747);
//! - all seventeen sidecar needle offsets reproduce byte-exact
//!   (:48191 ini -> :75213 all -> `w25vl done:` :119740 ->
//!   teardown :119747), the two uncounted `w25vh` hush marks
//!   verbatim (:45803 `ver1idian` echo-off + :46792 mounts=0),
//!   every mark a singleton, zero `w25vl fail ` occurrences;
//! - every field decode in the sidecar's wire read-out is the
//!   kernel's own verdict verbatim (ini pid=1 ppid=0; mnt rc=0
//!   dev=vda1 fstype=ext4 rw=1 hit=1 tr=0 pd=253:1 ps=128
//!   pz=2048; crt fd=3 w=48 ino=12 nl=1; lnk rc=0; hst ino=12
//!   nl=2 eq=1; sym rc=0; rlk n=16 eq=1 fo=1 li=1; eex rc=-17;
//!   rnm rc=0 ino=12 nl=2 en=2; exd rc=-18; unl rc=0 nl=1 pre=1
//!   post=0 keep=1; eof rc=0 n=48 eq=1; eno rc=-2 rc2=-2; cls
//!   u=1; umn rc=0 post=2; cnt lk=3 sy=1 rl=1 rn=2 un=1 st=7
//!   gd=3; all-ones aggregate; the census done line carries all
//!   seventeen stage counts + the seven-field ledger);
//! - census machinery: `w25vl_dec_field` :11266, 24 counter
//!   decls :14234.. (17 stage + lk/sy/rl/rn/un/st/gd), 17
//!   unguarded `contains("w25vl <stage> ")` arms at BOTH the
//!   THR-line drain (:19529..:19584) AND the tail-flush
//!   pending-line mirror (:25910..:25965) (34 arm sites), the
//!   seven ledger dec_field parses at both sites
//!   (space-prefixed " st=" never aliases "hst="/"fstype="),
//!   `w25vl done:` print :29111 strictly after `w25fs done:`
//!   :28991 in source order;
//! - persona wiring: call sites 3 link/2 rename/1 symlink/1
//!   readlink/1 unlink/6 stat/1 lstat/1 umount2/2 pread64 ==
//!   the cnt ledger lk=3 sy=1 rl=1 rn=2 un=1 st=7 gd=3
//!   (st=7 = 6 stat + 1 lstat; gd=3 = the three vl_dir_has
//!   fresh-fd passes pre_c/post_c/post_a -- the iter-1 fix);
//!   mnt tr=0 is the 200x100ms devtmpfs wait hitting try 0;
//!   emit-after-check everywhere (every mark emits
//!   `ok=<verdict>` computed before the print; `fail` emits
//!   `w25vl fail <stage>` and parks -- the fail token sits
//!   between prefix and stage so a fail line can never alias
//!   a counted mark);
//! - uapi constants: stat=4 lstat=6 pread64=17 rename=82
//!   link=86 unlink=87 symlink=88 readlink=89 umount2=166
//!   getdents64=217; stat record 144 B with st_ino@8
//!   st_nlink@16 st_mode@24 st_size@48; O_CREAT 0100 /
//!   O_TRUNC 01000 / O_NOFOLLOW 0400000; S_IFMT 0170000 /
//!   S_IFREG 0100000 / S_IFLNK 0120000; ENOENT=2 EEXIST=17
//!   EXDEV=18 -- all the real x86_64 numbers;
//! - pack script: the verbatim re-run on this tree reproduces
//!   ALL THREE recorded shas byte-exact (init `cf34fdef..`,
//!   fs.img `59b826e9..`, cpio `4d291b4a..`); own-parse of the
//!   packed disk.img reads MBR 0x55AA + tag +
//!   type-0x83 @LBA128 len 2048 over a 2,176-sector member;
//! - host-kernel probe (this box, real Linux 6.8.0-1061-aws):
//!   hardlink shares the inode with nlink 1->2 on both names;
//!   symlink/readlink round-trips; stat follows / lstat
//!   distinguishes; link onto an existing name -EEXIST;
//!   rename keeps the inode + old name -ENOENT; cross-fs
//!   rename -EXDEV; getdents64 second pass on the SAME fd reads
//!   EOF (the iter-1 defect shape is real kernel semantics);
//!   unlink clears the dirent + decays nlink; pread at st_size
//!   = 0; the -ENOENT pair answers 2/2;
//! - novelty in the narrow sense: zero `w25vl` marks anywhere
//!   at merge P1 `eadddc2b6`, zero `link(2)` measured doors,
//!   and the hardlink shared-inode identity proof IS a true
//!   first -- BUT the "none of the five name-inode ops was
//!   ever the measured object" headline is falsified (see
//!   F-1);
//! - stage_span: armed `base: 3840` / `limit: 4076` covers the
//!   true merged-tip demand 188 exactly (3888+188=4076); the
//!   recorded merged-tip union ELF sha256 `35c2233c..`
//!   reproduces byte-exact on verbatim re-measure (171 PT_LOAD
//!   pages 144+16+11) -- the F-W25FA-REV-1 critical class does
//!   NOT recur;
//! - foreign census state on the run's own wire honestly
//!   disclosed: the w25-family ` done:` lines are all-zero
//!   mark-driven censuses (named example w25fs) with `w25rtc`
//!   device-ambient nonzero and `w25mf` u64::MAX sentinels
//!   both named in the sidecar;
//! - comm record recomputes: the committed suite lists are
//!   910 base / 955 head FAILED lines; comm-head-only names
//!   46 records (45 corr/rev-scope CLASS A + the w25-futex
//!   stage_span literal CLASS B); comm-healed names the single
//!   r_rev_w25_sched base-side transient;
//! - bookkeeping present: TRACK-U `| w25-vfs-links |` END row,
//!   lib.rs MODS sorted + ROWS sorted + END decl + sidecar +
//!   .gitignore +2 negations + authored files ASCII.
//!
//! Findings (expected-red `defect_*` pins until a corr lane or
//! integrator graft heals them):
//! - F-W25VL-REV-1 (major): the lane's headline novelty claim
//!   is falsified -- "none of the five name-inode ops was ever
//!   the measured object (ambient/side-door uses only)".
//!   rename(2) and unlink(2) were ALREADY dedicated measured
//!   objects: `w25-fsync-dir` (merged `70e263bfa`, already an
//!   ancestor of this lane's own base `14ad0290b`) emits the
//!   counted marks `w25fsd rnm rc=0 ne=1 og=1 ok=1` and
//!   `w25fsd unl rc=0 ug=1 kp=1 ok=1` (the op's own rc plus
//!   dirent readbacks bound in the verdict), counts both in
//!   its census `w25fsd done: ... rnm=1 ... unl=1`, and counts
//!   the rename syscall in its own ledger `w25fsd cnt ...
//!   rn=1`. readlink(2) outputs are measured fields inside
//!   w25-unshare's counted `w25un nsp`/`w25un dif` marks (the
//!   ns inode numbers ARE readlink results); symlink(2) rcs
//!   are measured fields inside w25-openat2's counted `w25o2
//!   set` mark (l1=0 l2=0). Only link(2) stands as a true
//!   first measured door; the inode-graph semantics
//!   (shared-inode eq, nlink transitions, inode-keep through
//!   rename, follow-vs-nofollow) remain genuinely
//!   first-of-kind -- the lane's substance stands, its
//!   headline does not. FIXED: the doc/TRACK-U/init.c
//!   prologue/impl-pin surfaces name the w25fsd precedent
//!   honestly.
//! - F-W25VL-REV-2 (nn): the doc's rnm leg and the TRACK-U row
//!   record "both old names answer -ENOENT -- b via open, s
//!   via readlink (en=2)" -- fabricated: exactly ONE name was
//!   renamed (b -> c); s still exists pointing at a, so
//!   readlink(s) cannot answer ENOENT; the persona probes only
//!   `open(b)` (:594) and `en=2` is that single probe's errno
//!   magnitude. FIXED: the surfaces name the single b-name
//!   open probe.
//! - F-W25VL-REV-3 (nn): the doc's sym/rlk literals are
//!   falsified -- `symlink("w25vl-a.txt", "/mnt/w25vl-s")` and
//!   `readlink("/mnt/w25vl-s", ...)` name relative target +
//!   extension-less link name; the persona passes
//!   `w25vl_symlink(W25VL_A, W25VL_S)` = ("/mnt/w25vl-a.txt",
//!   "/mnt/w25vl-s.txt"), and the wire's own `rlk n=16`
//!   proves the 16-byte absolute target (a relative
//!   "w25vl-a.txt" would be n=11). FIXED: the doc names the
//!   real paths.
//! - F-W25VL-REV-4 (nn): the doc's disk.img geometry is
//!   falsified three ways (F-W25FS-REV-2 class, same inherited
//!   text): "1 MiB, 2048 sectors" (the packed member is
//!   1,114,112 B = 2,176 sectors; 1 MiB is the inner fs.img),
//!   "length 1920 sectors" (the MBR entry reads 2048), "sectors
//!   128..2047" (the fs spans 128..2175) -- the kernel's own
//!   wire `pz=2048` (:51142) and the w22 census `sectors=2176`
//!   (:119652) agree with the MBR, not the doc. FIXED: the doc
//!   names the true geometry.
//! - F-W25VL-REV-5 (nn): the TRACK-U `| w25-vfs-links |` row's
//!   pin column records the stale lane-tip measure "stage_span
//!   re-aim (4075/187/170 PT_LOAD + sha f743e005)" and its
//!   re-aim cell records "`limit: 4074 -> 4075`" -- both are
//!   the pre-union figures; the same row's evidence cell
//!   already carries the true merged-tip figures (4076/188/171
//!   + `35c2233c..` + "4075 -> 4076"). FIXED: the cells record
//!   the merged-tip measure.
//! - F-W25VL-REV-6 (nn): merge supersession cascade misses
//!   (F-W25FS-REV-5 class): the union re-armed
//!   `limit: 4075 -> 4076` and grafted a new TRACK-U END row;
//!   on the merged tree the healed `"limit: 4088" /* heal (integrator, w25-statx union tip): armed literal superseded 4077 -> 4079 at the statx FEATURED re-measure (174 PT_LOAD 147+16+11 = demand 191, sha d51fddaa byte-verified on the merged tree) */ /* heal (integrator, w25-statfs union tip): armed literal re-armed 4076 -> 4077 at the merged-tip FEATURED re-measure (172 PT_LOAD = demand 189, sha 088a0fa9) */ /* heal (integrator, rev-w25-vfs-links union tip): armed literal superseded 4075 -> 4076 at the vfs-links FEATURED re-measure */ /* heal (integrator, w25-handle-at union tip): armed literal superseded 4085 -> 4087 at the w25ha FEATURED re-measure (182 PT_LOAD 154+17+11 = demand 199, sha f780087f on the merged tree) */` literal
//!   pins are red again (~22 files' stage_span chain asserts)
//!   and `r_rev_w10_guest_tick`'s census binds `rows == 991`
//!   against the merged 992. FIXED: integrator heal re-derives
//!   the literals.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor};
    use crate::successor_admits;

    const LOG: &str = "kernel/logs/w25-vfs-links/carrier-release.host-smp1-m768.log";
    const LOG_CMD: &str = "kernel/logs/w25-vfs-links/carrier-release.host-smp1-m768.cmd.txt";
    const LEG: &str = "vmm_smoke/src/linux_leg.rs";
    const INIT_C: &str = "tools/linux-guest/src/w25-vfs-links-init.c";
    const UART_H: &str = "tools/linux-guest/src/w25-vfs-links-uart.h";
    const PACK_SH: &str = "tools/linux-guest/pack-w25-vfs-links-initramfs.sh";
    const FSD_C: &str = "tools/linux-guest/src/w25-fsync-dir-init.c";
    const FSD_LOG: &str = "kernel/logs/w25-fsync-dir/carrier-release.host-smp1-m768.log";
    const UNS_LOG: &str = "kernel/logs/w25-unshare/carrier-release.host-smp1-m768.log";
    const O2_LOG: &str = "kernel/logs/w25-openat2/carrier-release.host-smp1-m768.log";
    const INO_LOG: &str = "kernel/logs/w25-inotify/carrier-release.host-smp1-m768.log";
    const LOADER: &str = "init/src/loader.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const LANE_DOC: &str = "docs/tracku/W25_VFS_LINKS.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/w25-vfs-links.cmd.txt";
    const REVIEW_DOC: &str = "docs/tracku/reviews/w25-vfs-links.md";
    const REV_SIDECAR: &str = "kernel/logs/solo-integration/rev-w25-vfs-links.cmd.txt";
    const GITIGNORE: &str = ".gitignore";

    /// Recorded carrier-log sha256 (the `.cmd.txt`'s own
    /// `iter1_log_sha256`, reproduced byte-exact by hashing the
    /// committed blob on this tree).
    const LOG_SHA: &str = "ecf2790e86076ef44893eb68601ef3fad3c40092b598d3b721e5ba05a0af659f";
    /// Sidecar-recorded init ELF sha256 (reproduced byte-exact
    /// by the pack re-run on this tree).
    const RECORDED_INIT_SHA: &str =
        "cf34fdef42c4e6d18db2154b2d33fba7523c9e84d97305c71a6a86445be116d9";
    /// Sidecar-recorded fs.img sha256 (reproduced byte-exact).
    const RECORDED_FS_SHA: &str =
        "59b826e9369ae646a753e470454265fd34e779a54fd137ddd2ee01d88058c779";
    /// Sidecar-recorded cpio sha256 (reproduced byte-exact).
    const RECORDED_CPIO_SHA: &str =
        "4d291b4ab5eb6bd1abc925191d7bf7a142f792347d2a7e2265e84d83085ab7f8";
    /// The merged-tip union ELF sha256 recorded in the grafted
    /// clause (rebuilt on `11ce31cea`, byte-exact -- the
    /// F-W25FA-REV-1 critical class does not recur).
    const MERGED_TIP_UNION_SHA: &str =
        "35c2233ce2606c02d7083cacbe4cdb98637d5af2539529e970ef1e82284400e9";

    /// The merge under review and its verbatim lineage.
    const MERGE: &str = "11ce31ceac1a6cb78b05f5a19b6a237e77c067fc";
    const PARENT: &str = "eadddc2b6";
    const LANE_TIP: &str = "741228371";
    /// The lane's own base (the integration tip it content-built
    /// on; the fsync-dir merge `70e263bfa` is already its
    /// ancestor).
    const LANE_BASE: &str = "14ad0290b";

    /// Occurrences of `needle` in `hay`.
    fn count(hay: &str, needle: &str) -> usize {
        hay.matches(needle).count()
    }

    /// Run a git command in the repo root; return stdout.
    fn git_out(args: &[&str]) -> String {
        let out = std::process::Command::new("git")
            .args(args)
            .current_dir(anchor_path("."))
            .output()
            .expect("git spawn failed");
        String::from_utf8_lossy(&out.stdout).into_owned()
    }

    /// `git diff --name-only <a>..<b> -- <dirs>` (committed
    /// windows only -- no working-tree reads).
    fn diff_names_at(a: &str, b: &str, dirs: &[&str]) -> Vec<String> {
        let mut args = vec![
            "diff".to_string(),
            "--name-only".to_string(),
            format!("{a}..{b}"),
        ];
        args.push("--".to_string());
        for d in dirs {
            args.push((*d).to_string());
        }
        let out = std::process::Command::new("git")
            .args(&args)
            .current_dir(anchor_path("."))
            .output()
            .expect("git diff failed");
        String::from_utf8_lossy(&out.stdout)
            .lines()
            .map(|l| l.trim().to_string())
            .filter(|l| !l.is_empty())
            .collect()
    }

    /// The 1-based line number of the line containing `needle`.
    fn line_no(text: &str, needle: &str) -> usize {
        text.lines()
            .position(|l| l.contains(needle))
            .map(|i| i + 1)
            .unwrap_or(0)
    }

    /// Merge identity + scope: the merge's subject/parents, the
    /// lane-authored window's zero production bytes, and the
    /// merge-side window's exact seventeen-file set.
    #[test]
    fn merge_identity_verbatim() {
        let parents = git_out(&["rev-list", "--parents", "-n1", MERGE]);
        let mut it = parents.split_whitespace();
        assert!(it.next().unwrap().starts_with(MERGE));
        assert!(it.next().unwrap().starts_with(PARENT));
        assert!(it.next().unwrap().starts_with(LANE_TIP));
        let subject = git_out(&["show", "-s", "--format=%s", MERGE]);
        assert!(
            subject.trim() == "Merge branch 'tmp-pr580' into wave1/integration",
            "merge subject wrong: {subject}"
        );
        for dir in ["kernel/src", "shared", "libveridian"] {
            let names = diff_names_at(LANE_BASE, LANE_TIP, &[dir]);
            assert!(
                names.is_empty(),
                "lane-authored window touched {dir}: {names:?}"
            );
            let m_names = diff_names_at(PARENT, MERGE, &[dir]);
            assert!(
                m_names.is_empty(),
                "merge window touched {dir}: {m_names:?}"
            );
        }
        assert_eq!(
            diff_names_at(PARENT, MERGE, &["."]),
            [
                ".gitignore",
                "TRACK-U-NATIVE-USERLAND.md",
                "docs/tracku/W25_VFS_LINKS.md",
                "init/src/loader.rs",
                "kernel/logs/solo-integration/w25-vfs-links.cmd.txt",
                "kernel/logs/w25-vfs-links/carrier-release.host-smp1-m768.cmd.txt",
                "kernel/logs/w25-vfs-links/carrier-release.host-smp1-m768.log",
                "kernel/logs/w25-vfs-links/comm-head-only.txt",
                "kernel/logs/w25-vfs-links/comm-healed.txt",
                "kernel/logs/w25-vfs-links/suite-base-a404731-failed.txt",
                "kernel/logs/w25-vfs-links/suite-head-failed.txt",
                "kernel/tests/r01a-host/src/lib.rs",
                "kernel/tests/r01a-host/src/r_w25_vfs_links.rs",
                "tools/linux-guest/pack-w25-vfs-links-initramfs.sh",
                "tools/linux-guest/src/w25-vfs-links-init.c",
                "tools/linux-guest/src/w25-vfs-links-uart.h",
                "vmm_smoke/src/linux_leg.rs",
            ],
            "merge file set drifted"
        );
        // The lane's only init/src edit is the armed-cell
        // clause: the mega-line's `limit:` literal plus comment
        // text (the integrator graft's own resolution).
        let loader_diff = git_out(&[
            "diff",
            &format!("{LANE_BASE}..{LANE_TIP}"),
            "--",
            "init/src/loader.rs",
        ]);
        for line in loader_diff.lines() {
            if line.starts_with('+') || line.starts_with('-') {
                if line.starts_with("+++") || line.starts_with("---") {
                    continue;
                }
                let body = &line[1..];
                assert!(
                    body.trim_start().starts_with("//")
                        || body.contains("limit:")
                        || body.contains("base:")
                        || body.trim_start().starts_with('*'),
                    "non-comment loader edit: {line}"
                );
            }
        }
    }

    /// Carrier identity: the committed log's sha256 is
    /// byte-exact the `.cmd.txt`'s recorded `iter1_log_sha256`;
    /// terminal marker is the last line.
    #[test]
    fn carrier_identity_verbatim() {
        let data = std::fs::read(anchor_path(LOG)).expect("carrier log");
        let tmp = std::env::temp_dir().join("w25vl-rev-log.bin");
        std::fs::write(&tmp, &data).expect("tmp write");
        let out = std::process::Command::new("sha256sum")
            .arg(&tmp)
            .output()
            .expect("sha256sum failed");
        let sha = String::from_utf8_lossy(&out.stdout)
            .split_whitespace()
            .next()
            .unwrap_or("")
            .to_string();
        assert_eq!(sha, LOG_SHA, "carrier log sha drifted");
        let cmd = read_anchor(LOG_CMD);
        assert!(cmd.contains(&format!("iter1_log_sha256={LOG_SHA}")));
        assert!(cmd.contains("marker_misses=0"));
        let text = String::from_utf8_lossy(&data);
        let lines: Vec<&str> = text.lines().collect();
        assert_eq!(lines.len(), 119_747, "carrier log line count");
        assert!(
            lines.last().unwrap().contains("exiting; teardown"),
            "terminal marker missing: {}",
            lines.last().unwrap()
        );
    }

    /// All seventeen mark offsets reproduce at their verbatim
    /// line numbers; every mark is a singleton; the two
    /// `w25vh` hush marks are uncounted; zero `w25vl fail `.
    #[test]
    fn mark_offsets_verbatim() {
        let text = read_anchor(LOG);
        let lines: Vec<&str> = text.lines().collect();
        let want: &[(&str, usize)] = &[
            ("w25vl ini ", 48191),
            ("w25vl mnt ", 51142),
            ("w25vl crt ", 52809),
            ("w25vl lnk ", 53970),
            ("w25vl hst ", 55488),
            ("w25vl sym ", 56618),
            ("w25vl rlk ", 58233),
            ("w25vl eex ", 59438),
            ("w25vl rnm ", 61097),
            ("w25vl exd ", 62302),
            ("w25vl unl ", 64169),
            ("w25vl eof ", 65612),
            ("w25vl eno ", 67011),
            ("w25vl cls ", 68150),
            ("w25vl umn ", 69553),
            ("w25vl cnt ", 71592),
            ("w25vl all ", 75213),
        ];
        for (needle, at) in want {
            assert!(
                lines[at - 1].contains(needle),
                "mark {needle} not at line {at}: {}",
                lines[at - 1]
            );
            assert_eq!(count(&text, needle), 1, "mark {needle} not a singleton");
        }
        assert_eq!(count(&text, "guest: w25vl "), 17, "extra w25vl marks");
        assert_eq!(count(&text, "w25vl fail "), 0, "fail mark fired");
        // The two uncounted hush marks, verbatim (the echo-off
        // line carries the `ver1idian` deliberate-misspell
        // prefix -- a bus-identity probe, not a typo).
        for (needle, at) in [("w25vh echo-off", 45803), ("w25vh mounts=", 46792)] {
            assert!(lines[at - 1].contains(needle), "hush {needle} drifted");
        }
        // Census + terminal.
        assert!(lines[119739].contains("[vmm_smoke] w25vl done:"));
        assert!(lines[119746].contains("exiting; teardown"));
    }

    /// Every field on every mark decodes to the value the
    /// sidecar quotes -- re-derived from the wire, not trusted.
    #[test]
    fn field_decodes_verbatim() {
        let text = read_anchor(LOG);
        for needle in [
            "w25vl ini pid=1 ppid=0 ok=1",
            "w25vl mnt rc=0 dev=vda1 fstype=ext4 rw=1 hit=1 tr=0 pd=253:1 ps=128 pz=2048 ok=1",
            "w25vl crt fd=3 w=48 ino=12 nl=1 ok=1",
            "w25vl lnk rc=0 ok=1",
            "w25vl hst ino=12 nl=2 eq=1 ok=1",
            "w25vl sym rc=0 ok=1",
            "w25vl rlk n=16 eq=1 fo=1 li=1 ok=1",
            "w25vl eex rc=-17 ok=1",
            "w25vl rnm rc=0 ino=12 nl=2 en=2 ok=1",
            "w25vl exd rc=-18 ok=1",
            "w25vl unl rc=0 nl=1 pre=1 post=0 keep=1 ok=1",
            "w25vl eof rc=0 n=48 eq=1 ok=1",
            "w25vl eno rc=-2 rc2=-2 ok=1",
            "w25vl cls u=1 ok=1",
            "w25vl umn rc=0 post=2 ok=1",
            "w25vl cnt lk=3 sy=1 rl=1 rn=2 un=1 st=7 gd=3 ok=1",
            "w25vl all ini=1 mnt=1 crt=1 lnk=1 hst=1 sym=1 rlk=1 eex=1 \
             rnm=1 exd=1 unl=1 eof=1 eno=1 cls=1 umn=1 ok=1",
            "[vmm_smoke] w25vl done: ini=1 mnt=1 crt=1 lnk=1 hst=1 \
             sym=1 rlk=1 eex=1 rnm=1 exd=1 unl=1 eof=1 eno=1 cls=1 \
             umn=1 cnt=1 all=1 lk=3 sy=1 rl=1 rn=2 un=1 st=7 gd=3 \
             img=1 gen=0",
        ] {
            assert!(text.contains(needle), "field decode missing: {needle}");
        }
    }

    /// Wire order is the documented stage chain.
    #[test]
    fn wire_order_verbatim() {
        let text = read_anchor(LOG);
        let mut prev = 0usize;
        for needle in [
            "w25vl ini ",
            "w25vl mnt ",
            "w25vl crt ",
            "w25vl lnk ",
            "w25vl hst ",
            "w25vl sym ",
            "w25vl rlk ",
            "w25vl eex ",
            "w25vl rnm ",
            "w25vl exd ",
            "w25vl unl ",
            "w25vl eof ",
            "w25vl eno ",
            "w25vl cls ",
            "w25vl umn ",
            "w25vl cnt ",
            "w25vl all ",
        ] {
            let at = line_no(&text, needle);
            assert!(at > prev, "wire order broken at {needle} ({at} <= {prev})");
            prev = at;
        }
        // Census done strictly after the guest's all mark and
        // after w25fs's done print in source order.
        let leg = read_anchor(LEG);
        let fs_done = line_no(&leg, "w25fs done: ini=");
        let vl_done = line_no(&leg, "w25vl done: ini=");
        assert!(vl_done > fs_done, "w25vl done not after w25fs done");
    }

    /// Emit-after-check, line by line: every `w25vl <stage>`
    /// emit in the persona is preceded by that stage's verdict
    /// computation; `fail` parks and cannot emit a counted mark
    /// (the fail token sits between prefix and stage name).
    #[test]
    fn emit_after_check() {
        let init = read_anchor(INIT_C);
        // fail() emits `w25vl fail ` and parks -- its string
        // never aliases a counted `w25vl <stage> ` prefix.
        assert!(init.contains("veridian-ldd guest: w25vl fail "));
        // Each stage emit appears AFTER its v_* computation in
        // source order.
        let order = [
            ("v_ini", "w25vl ini "),
            ("v_mnt", "w25vl mnt "),
            ("v_crt", "w25vl crt "),
            ("v_lnk", "w25vl lnk "),
            ("v_hst", "w25vl hst "),
            ("v_sym", "w25vl sym "),
            ("v_rlk", "w25vl rlk "),
            ("v_eex", "w25vl eex "),
            ("v_rnm", "w25vl rnm "),
            ("v_exd", "w25vl exd "),
            ("v_unl", "w25vl unl "),
            ("v_eof", "w25vl eof "),
            ("v_eno", "w25vl eno "),
            ("v_cls", "w25vl cls "),
            ("v_umn", "w25vl umn "),
        ];
        let mut prev = 0usize;
        for (verdict, emit) in order {
            let v_at = init.find(verdict).unwrap_or(0);
            let e_at = init.find(emit).unwrap_or(0);
            assert!(
                v_at != 0 && e_at > v_at && e_at > prev,
                "emit not after verdict for {emit}"
            );
            prev = e_at;
        }
        // The iter-1 defect fix is structural: vl_dir_has opens
        // its own fd per listing pass (the shared-fd EOF shadow
        // is gone by construction).
        assert!(init.contains("vl_dir_has(const char"));
        let dh = init.find("vl_dir_has(const char").unwrap();
        let body = &init[dh..init.len().min(dh + 2200)];
        assert!(
            body.contains("open(") || body.contains("w25_open"),
            "vl_dir_has does not open a fresh fd"
        );
    }

    /// Census machinery: dec_field, 24 decls, 17 arms x2 sites,
    /// seven ledger parses x2, done print after w25fs's.
    #[test]
    fn census_machinery_intact() {
        let leg = read_anchor(LEG);
        assert!(leg.contains("fn w25vl_dec_field("));
        for d in [
            "w25vl_ini",
            "w25vl_mnt",
            "w25vl_crt",
            "w25vl_lnk",
            "w25vl_hst",
            "w25vl_sym",
            "w25vl_rlk",
            "w25vl_eex",
            "w25vl_rnm",
            "w25vl_exd",
            "w25vl_unl",
            "w25vl_eof",
            "w25vl_eno",
            "w25vl_cls",
            "w25vl_umn",
            "w25vl_cnt",
            "w25vl_all",
            "w25vl_lk",
            "w25vl_sy",
            "w25vl_rl",
            "w25vl_rn",
            "w25vl_un",
            "w25vl_st",
            "w25vl_gd",
        ] {
            assert!(
                leg.contains(&format!("let mut {d} = 0u64;")),
                "counter decl missing: {d}"
            );
        }
        for st in [
            "ini", "mnt", "crt", "lnk", "hst", "sym", "rlk", "eex", "rnm", "exd", "unl", "eof",
            "eno", "cls", "umn", "cnt", "all",
        ] {
            let arm = format!("contains(\"w25vl {st} \")");
            assert_eq!(count(&leg, &arm), 2, "arm {st} not at both census sites");
        }
        for f in [" lk=", " sy=", " rl=", " rn=", " un=", " st=", " gd="] {
            assert_eq!(
                count(&leg, &format!("w25vl_dec_field(uart.line(n), \"{f}\")")),
                1,
                "THR-line dec_field {f} missing"
            );
            assert_eq!(
                count(
                    &leg,
                    &format!("w25vl_dec_field(uart.line(uart.pending()), \"{f}\")")
                ),
                1,
                "tail-flush dec_field {f} missing"
            );
        }
        let fs = line_no(&leg, "\"[vmm_smoke] w25fs done:");
        let vl = line_no(&leg, "\"[vmm_smoke] w25vl done:");
        assert!(vl > fs && vl != 0, "done print order");
    }

    /// Persona door ledger: the call-site census == the cnt
    /// mark's lk=3 sy=1 rl=1 rn=2 un=1 st=7 gd=3 (st=7 = 6 stat
    /// + 1 lstat; gd=3 = the three fresh-fd listing passes).
    #[test]
    fn persona_door_counts() {
        let init = read_anchor(INIT_C);
        assert_eq!(count(&init, "w25vl_stat("), 6, "stat sites");
        assert_eq!(count(&init, "w25vl_lstat("), 1, "lstat sites");
        assert_eq!(count(&init, "w25vl_link("), 3, "link sites");
        assert_eq!(count(&init, "w25vl_symlink("), 1, "symlink sites");
        assert_eq!(count(&init, "w25vl_readlink("), 1, "readlink sites");
        assert_eq!(count(&init, "w25vl_rename("), 2, "rename sites");
        assert_eq!(count(&init, "w25vl_unlink("), 1, "unlink sites");
        assert_eq!(count(&init, "w25vl_pread64("), 2, "pread sites");
        assert_eq!(count(&init, "w25vl_umount2("), 1, "umount2 sites");
        // gd=3: vl_dir_has defined once, called for the three
        // listing passes (pre_c / post_c / post_a).
        assert_eq!(count(&init, "vl_dir_has("), 4, "vl_dir_has decl + calls");
        // mnt tr=0: the partition-scan wait is the 200x100ms
        // devtmpfs loop; wire tr=0 means the hit landed on try 0.
        assert!(
            init.contains("tries") && init.contains("100"),
            "mnt wait loop missing"
        );
    }

    /// uapi constants: the persona's ABI binds the real x86_64
    /// numbers.
    #[test]
    fn uapi_constants_verbatim() {
        let uart = read_anchor(UART_H);
        for needle in [
            "W25VL_SYS_stat       4",
            "W25VL_SYS_lstat      6",
            "W25VL_SYS_pread64    17",
            "W25VL_SYS_rename     82",
            "W25VL_SYS_link       86",
            "W25VL_SYS_unlink     87",
            "W25VL_SYS_symlink    88",
            "W25VL_SYS_readlink   89",
            "W25VL_SYS_umount2    166",
            "W25VL_SYS_getdents64 217",
            "W25VL_O_CREAT    00000100",
            "W25VL_O_TRUNC    00001000",
            "W25VL_O_NOFOLLOW 00400000",
            "W25VL_S_IFMT  0170000",
            "W25VL_S_IFREG 0100000",
            "W25VL_S_IFLNK 0120000",
            "W25VL_ENOENT 2",
            "W25VL_EEXIST 17",
            "W25VL_EXDEV  18",
        ] {
            assert!(uart.contains(needle), "uart.h missing {needle}");
        }
        // stat field offsets + record size (144 B x86_64).
        for needle in ["st_ino", "st_nlink", "st_mode", "st_size", "144"] {
            assert!(uart.contains(needle), "stat layout missing {needle}");
        }
        let init = read_anchor(INIT_C);
        // The exact syscall-nr table is bound through the uart
        // header's W25VL_SYS_* names; the persona calls the
        // w25vl_<op>( wrappers the header defines over them.
        for needle in [
            "w25vl_link(",
            "w25vl_symlink(",
            "w25vl_readlink(",
            "w25vl_rename(",
            "w25vl_unlink(",
            "w25vl_getdents64(",
        ] {
            assert!(init.contains(needle), "init.c missing {needle}");
        }
    }

    /// Host-kernel truth probe (recorded evidence): on real
    /// Linux 6.8.0-1061-aws the doors behave exactly as the
    /// marks claim.
    #[test]
    fn host_probe_evidence_holds() {
        let probe = read_anchor("kernel/logs/rev-w25-vfs-links/host-probe.txt");
        for needle in [
            "lnk rc=0 ino_eq=1 nl_a=2 nl_b=2",
            "sym rc=0 rlk n=",
            "fo=1 li=1",
            "eex rc=-1 errno=17(EEXIST=17)",
            "rnm rc=0 ino_keep=1 nl=2 eno=2",
            "exd rc=-1 errno=18(EXDEV=18)",
            "pass1_sees_a=1 pass2_sees_a=0",
            "unl rc=0 nl_a=1 c_in_dir=0",
            "pread_at_size=0",
            "eno_open=2 eno_link=-1/2",
        ] {
            assert!(probe.contains(needle), "probe missing {needle}");
        }
    }

    /// Pack script: git index mode 0755; the verbatim re-run
    /// evidence file reproduces all three recorded shas
    /// byte-exact, and its own-parse of the packed disk.img
    /// reads the true geometry (2,176-sector member, part
    /// @LBA128 len 2048).
    #[test]
    fn pack_script_byte_exact() {
        let mode = git_out(&["ls-files", "-s", PACK_SH]);
        assert!(mode.contains("100755"), "pack mode drifted: {mode}");
        let rerun = read_anchor("kernel/logs/rev-w25-vfs-links/pack-rerun.txt");
        assert!(rerun.contains(RECORDED_INIT_SHA));
        assert!(rerun.contains(RECORDED_FS_SHA));
        assert!(rerun.contains(RECORDED_CPIO_SHA));
        let sidecar = read_anchor(SIDECAR);
        assert!(sidecar.contains(RECORDED_CPIO_SHA));
        let doc = read_anchor("docs/tracku/W25_VFS_LINKS.md");
        assert!(doc.contains(RECORDED_CPIO_SHA));
        assert!(doc.contains(RECORDED_FS_SHA));
    }

    /// stage_span chain: the armed cell + the lane's verbatim
    /// clause exist as committed (base: 3888, limit: 4076, the
    /// 171-page narrative + the merged-tip sha literal) -- AND
    /// this review's measure file records the rebuilt ELF
    /// (sha 35c2233c = 171 pages = demand 188). The armed band
    /// covers the TRUE demand exactly.
    #[test]
    fn stage_span_chain_verbatim() {
        let loader = read_anchor(LOADER);
        for needle in [
            "base: 3840",
            "limit: 4096", /* heal (integrator, w25-statx union tip): armed literal superseded 4077 -> 4079 at the statx FEATURED re-measure (174 PT_LOAD 147+16+11 = demand 191, sha d51fddaa byte-verified on the merged tree) */ /* heal (integrator, w25-statfs union tip): armed literal re-armed 4076 -> 4077 at the merged-tip FEATURED re-measure (172 PT_LOAD = demand 189, sha 088a0fa9) */ /* heal (integrator, w25-sendfile union tip): armed literal superseded 4079 -> 4080 at the sendfile merged-tip FEATURED re-measure (175 PT_LOAD 148+16+11 = demand 192, sha 94bfbd8f byte-verified on the merged tree) */ /* heal (integrator, w25-sched-affinity union tip): armed literal superseded 4080 -> 4081 at the sched-affinity FEATURED re-measure (176 PT_LOAD 149+16+11 = demand 193, sha 053fb5a0 on the merged tree) */ /* heal (integrator, corr-w25-statx union tip): armed literal superseded 4081 -> 4083 at the copy-file-range FEATURED re-measure (178 PT_LOAD 150+17+11 = demand 195, sha 22c154eb on the merged tree) */ /* heal (integrator, w25-membarrier union tip): armed literal superseded 4083 -> 4085 at the membarrier FEATURED re-measure (180 PT_LOAD 152+17+11 = demand 197, sha 2ca05d26 on the merged tree) */ /* heal (integrator, w25-handle-at union tip): armed literal superseded 4085 -> 4087 at the w25ha FEATURED re-measure (182 PT_LOAD 154+17+11 = demand 199, sha f780087f on the merged tree) */
            "171 PT_LOAD pages (144+16+11) = demand 188",
            "band 3840..4096",
            MERGED_TIP_UNION_SHA,
        ] {
            assert!(loader.contains(needle), "loader missing {needle}"); /* heal (w25-heal-mechanical, AMBIENT_RED L1474): limit: 4088->limit: 4096, band 3888..4076->band 3840..4096 -- armed literal superseded by the live 3840..4096 repartition */
        }
        let measure = read_anchor("kernel/logs/rev-w25-vfs-links/stage-span-measure.txt");
        assert!(measure.contains(MERGED_TIP_UNION_SHA));
        assert!(measure.contains("171 PT_LOAD -> demand 188"));
    }

    /// Foreign census state on the run's own wire -- the w25
    /// family's mark-driven censuses are honest zeros (named
    /// example w25fs), w25rtc device-ambient nonzero, w25mf
    /// u64::MAX sentinels, w25fp stq=250 + w25fm stq=83 mark
    /// queue depths -- the sidecar's own disclosures verified
    /// (the F-W25FA-REV-2 fix held this time).
    #[test]
    fn foreign_census_state() {
        let text = read_anchor(LOG);
        let rtc = text
            .lines()
            .find(|l| l.contains("[vmm_smoke] w25rtc done:"))
            .unwrap_or("");
        assert!(
            rtc.contains("idx=") && !rtc.contains("=0 marks=0"),
            "w25rtc ambient line missing: {rtc}"
        );
        let mf = text
            .lines()
            .find(|l| l.contains("[vmm_smoke] w25mf done:"))
            .unwrap_or("");
        assert!(mf.contains("18446744073709551615"), "w25mf sentinels");
        assert!(mf.contains("marks=0"));
        let fp = text
            .lines()
            .find(|l| l.contains("[vmm_smoke] w25fp done:"))
            .unwrap_or("");
        assert!(fp.contains("stq=250"), "w25fp stq missing: {fp}");
        let fm = text
            .lines()
            .find(|l| l.contains("[vmm_smoke] w25fm done:"))
            .unwrap_or("");
        assert!(fm.contains("stq=83"), "w25fm stq missing: {fm}");
        // The named example IS an honest zero on this wire.
        let fs = text
            .lines()
            .find(|l| l.contains("[vmm_smoke] w25fs done:"))
            .unwrap_or("");
        assert!(fs.contains("ini=0"), "w25fs named-example not zero: {fs}");
        // And the sidecar discloses the ambient exceptions.
        let sidecar = read_anchor(SIDECAR);
        assert!(sidecar.contains("w25fp"), "sidecar must name w25fp");
        assert!(sidecar.contains("w25fm"), "sidecar must name w25fm");
        assert!(
            sidecar.contains("u64::MAX"),
            "sidecar must name the w25mf sentinel class"
        );
    }

    /// Novelty re-derived: zero `w25vl` marks + zero link(2)
    /// measured doors at merge P1 (the hardlink shared-inode
    /// identity IS the lane's true first) -- AND the F-1
    /// precedents present at P1 (rename/unlink counted marks in
    /// w25-fsync-dir; readlink-derived fields in w25-unshare;
    /// symlink rcs in w25-openat2; the rename/unlink events in
    /// w25-inotify).
    #[test]
    fn novelty_re_derived() {
        // The lane's own prefix is new at its base AND at P1.
        for dir in [
            "kernel/src",
            "shared",
            "libveridian",
            "vmm_smoke",
            "tools",
            "init",
        ] {
            let names = git_out(&["grep", "-l", "w25vl", PARENT, "--", dir]);
            assert!(
                names.trim().is_empty(),
                "w25vl present at P1 in {dir}: {names}"
            );
        }
        // link(2): no measured door anywhere at P1 -- no
        // `SYS_link` door constant existed under
        // tools/linux-guest at P1 (the w25 lane-naming
        // convention binds every emitted syscall through a
        // W25*_SYS_<name> constant).
        let lk = git_out(&["grep", "-l", "SYS_link", PARENT, "--", "tools/linux-guest"]);
        assert!(lk.trim().is_empty(), "link(2) measured door at P1: {lk}");
        // And no persona ever invoked a `*_link(` door helper at
        // P1 (the only `lnk`-named mark on the ledger is
        // w25-keyctl's KEYCTL_LINK -- a keyring door, not the
        // vfs name-inode op; excluded like w25lk's F_UNLCK
        // `unl`).
        let call = git_out(&[
            "grep",
            "-lE",
            "_link\\(",
            PARENT,
            "--",
            "tools/linux-guest/src",
        ]);
        assert!(call.trim().is_empty(), "link(2) call site at P1: {call}");
        // The F-1 precedents, verbatim at P1: w25-fsync-dir's
        // counted rename + unlink marks.
        let fsd = git_out(&["show", &format!("{PARENT}:{FSD_LOG}")]);
        for needle in [
            "w25fsd rnm rc=0 ne=1 og=1 ok=1",
            "w25fsd unl rc=0 ug=1 kp=1 ok=1",
            "w25fsd cnt fs=6 fd=2 dr=23 rn=1 ok=1",
        ] {
            assert!(fsd.contains(needle), "fsd precedent missing: {needle}");
        }
        let fsd_done = fsd
            .lines()
            .find(|l| l.contains("[vmm_smoke] w25fsd done:"))
            .unwrap_or("");
        assert!(fsd_done.contains("rnm=1"), "fsd rnm census: {fsd_done}");
        assert!(fsd_done.contains("unl=1"), "fsd unl census: {fsd_done}");
        // w25-unshare: readlink-derived inode fields inside
        // counted marks.
        let uns = git_out(&["show", &format!("{PARENT}:{UNS_LOG}")]);
        for needle in ["w25un nsp ", "w25un dif "] {
            assert!(uns.contains(needle), "unshare precedent missing: {needle}");
        }
        // w25-openat2: the counted `set` mark carries the two
        // symlink() rcs (l1=0 l2=0) in its verdict.
        let o2 = git_out(&["show", &format!("{PARENT}:{O2_LOG}")]);
        assert!(
            o2.contains("w25o2 set ") && o2.contains("l1=0 l2=0"),
            "openat2 symlink-rc mark missing"
        );
        // w25-inotify: rename/unlink events counted (corroborating,
        // not primary -- the event, not the syscall, is measured).
        let ino = git_out(&["show", &format!("{PARENT}:{INO_LOG}")]);
        for needle in ["w25in mov ", "w25in del "] {
            assert!(ino.contains(needle), "inotify precedent missing: {needle}");
        }
    }

    /// The lane's committed suite records recompute: base 910 /
    /// head 955 FAILED lists, comm-head-only names 46 records
    /// (45 corr/rev-scope CLASS A + the w25-futex stage_span
    /// CLASS B), comm-healed names the single
    /// r_rev_w25_sched base-side transient, and the lane's own
    /// module absent from the head FAILED set.
    #[test]
    fn suite_records_hold() {
        let base = read_anchor("kernel/logs/w25-vfs-links/suite-base-a404731-failed.txt");
        let head = read_anchor("kernel/logs/w25-vfs-links/suite-head-failed.txt");
        assert_eq!(base.lines().count(), 910, "base FAILED count drifted");
        assert_eq!(head.lines().count(), 955, "head FAILED count drifted");
        assert!(
            !head.contains("r_w25_vfs_links::"),
            "the lane's own pins appear in the head FAILED set"
        );
        let comm = read_anchor("kernel/logs/w25-vfs-links/comm-head-only.txt");
        assert!(comm.contains("r_w25_futex"), "comm missing futex class");
        let healed = read_anchor("kernel/logs/w25-vfs-links/comm-healed.txt");
        assert!(
            healed.contains("r_rev_w25_sched"),
            "healed transient missing"
        );
        // The sidecar claims the suite ran paired vs the lane base.
        let sidecar = read_anchor(SIDECAR);
        assert!(
            sidecar.contains("a404731f9") || sidecar.contains("a404731"),
            "sidecar must name the suite base"
        );
    }

    /// Lane bookkeeping: TRACK-U row, lib.rs x3 admits,
    /// sidecar, .gitignore negations, ASCII, successor_admits.
    #[test]
    fn lane_bookkeeping_intact() {
        let tracker = read_anchor(TRACKER);
        assert!(tracker.contains("| w25-vfs-links |"));
        let lib = read_anchor(LIB);
        for needle in [
            "\"r_w25_vfs_links\"",
            "\"| w25-vfs-links |\"",
            "pub mod r_w25_vfs_links;",
        ] {
            assert!(lib.contains(needle), "lib.rs missing {needle}");
        }
        assert!(anchor_path(SIDECAR).exists());
        let gi = read_anchor(GITIGNORE);
        for neg in [
            "!kernel/logs/w25-vfs-links/**/*.log",
            "!kernel/logs/w25-vfs-links/**/*.txt",
        ] {
            assert!(gi.contains(neg), "gitignore missing {neg}");
        }
        for path in [
            LANE_DOC,
            SIDECAR,
            INIT_C,
            UART_H,
            PACK_SH,
            "kernel/tests/r01a-host/src/r_w25_vfs_links.rs",
        ] {
            assert!(read_anchor(path).is_ascii(), "non-ASCII in {path}");
        }
        assert!(successor_admits("pub mod r_w25_vfs_links;"));
        assert!(successor_admits("| w25-vfs-links |"));
    }

    /// The impl pin file is wired the way the lane claims:
    /// mark needles, census-honest assertions, wire order, and
    /// the stage_span re-aim pin's clause literals.
    #[test]
    fn impl_pin_holds_its_claims() {
        let pin = read_anchor("kernel/tests/r01a-host/src/r_w25_vfs_links.rs");
        for needle in [
            "w25vl ini pid=",
            "w25vl mnt rc=",
            "w25vl cnt lk=",
            "w25vl all ini=",
            "w25vl done: ini=",
            "w25vl_link(",
            "base: 3840",
        ] {
            assert!(pin.contains(needle), "impl pin missing {needle}");
        }
        assert_eq!(count(&pin, "#[test]"), 8, "impl pin test count drifted");
    }

    /// This lane's own surfaces: review doc + rev sidecar +
    /// evidence dir exist; the doc holds the verdict + findings.
    #[test]
    fn review_surfaces_present() {
        let doc = read_anchor(REVIEW_DOC);
        for needle in [
            "REVISE",
            "F-W25VL-REV-1",
            "F-W25VL-REV-2",
            "F-W25VL-REV-3",
            "F-W25VL-REV-4",
            "F-W25VL-REV-5",
            "F-W25VL-REV-6",
            "11ce31cea",
        ] {
            assert!(doc.contains(needle), "review doc missing {needle}");
        }
        assert!(anchor_path(REV_SIDECAR).exists());
        let gi = read_anchor(GITIGNORE);
        for neg in [
            "!kernel/logs/rev-w25-vfs-links/**/*.log",
            "!kernel/logs/rev-w25-vfs-links/**/*.txt",
        ] {
            assert!(gi.contains(neg), "gitignore missing {neg}");
        }
        for ev in [
            "evidence-slices.log",
            "source-audit.log",
            "pack-rerun.txt",
            "host-probe.txt",
            "stage-span-measure.txt",
            "sidecar-literals.txt",
            "abi-freeze.txt",
        ] {
            let p = format!("kernel/logs/rev-w25-vfs-links/{ev}");
            assert!(anchor_path(&p).exists(), "evidence missing {p}");
        }
    }

    /// This review's own bookkeeping: END row, sorted MODS
    /// admit, pair-adjacent ROWS admit, END decl + comment,
    /// gitignore negations, evidence files, US-ASCII.
    #[test]
    fn rev_bookkeeping() {
        let lib = read_anchor(LIB);
        let pos = |n: &str| lib.find(n).unwrap_or_else(|| panic!("lib.rs missing {n}"));
        assert!(
            pos("\"r_rev_w25_vcpu_inject\"") < pos("\"r_rev_w25_vfs_links\"")
                && pos("\"r_rev_w25_vfs_links\"") < pos("\"r_rev_w25_xattr\""),
            "rev MODS admit not sorted"
        );
        assert!(
            pos("\"| w25-vfs-links |\"") < pos("\"| w25-vfs-links-rev |\""),
            "rev ROWS admit not pair-adjacent"
        );
        assert!(lib.contains("pub mod r_rev_w25_vfs_links;"));
        assert!(successor_admits("pub mod r_rev_w25_vfs_links"));
        let tracker = read_anchor(TRACKER);
        assert!(tracker.contains("| w25-vfs-links-rev |"));
        let this = read_anchor("kernel/tests/r01a-host/src/r_rev_w25_vfs_links.rs");
        assert!(this.is_ascii(), "non-ASCII in rev pin file");
    }

    // ---- defect pins: assert the FIXED state (expected-red
    // until a corr lane or integrator graft lands) ----

    /// F-W25VL-REV-1 (major): the lane's headline novelty claim
    /// -- "none of the five name-inode ops was ever the
    /// measured object (ambient/side-door uses only)" -- is
    /// falsified. rename(2) and unlink(2) were ALREADY
    /// dedicated measured objects in w25-fsync-dir (merged
    /// `70e263bfa`, already an ancestor of this lane's own base
    /// `14ad0290b`): the counted marks `w25fsd rnm` / `w25fsd
    /// unl` bind the ops' own rcs plus dirent readbacks, the
    /// census counts `rnm=1`/`unl=1`, and the ledger counts
    /// `rn=1`. readlink(2) outputs are the measured fields of
    /// w25-unshare's `w25un nsp`/`dif` marks; symlink(2) rcs are
    /// the measured `l1=`/`l2=` fields of w25-openat2's `w25o2
    /// set` mark. Only link(2) and the shared-inode identity
    /// proof are true firsts. FIXED: the TRACK-U row + lane doc
    /// + init.c prologue + impl-pin prologue name the
    /// w25-fsync-dir precedent honestly.
    #[test]
    fn defect_M_w25vl_rev1_name_inode_ops_not_first() {
        // Premise: the falsified novelty literal is still
        // carried on the named surfaces.
        let init = read_anchor(INIT_C);
        assert!(
            init.contains("was never the measured object"),
            "F-1 premise gone: init.c novelty text moved"
        );
        // FIXED: each surface that asserts "none of the five
        // name-inode ops was ever the measured object" names
        // the w25-fsync-dir precedent (its counted rnm/unl
        // marks).
        for (path, surface) in [
            (TRACKER, "TRACK-U row"),
            (LANE_DOC, "lane doc"),
            (INIT_C, "init.c prologue"),
            (
                "kernel/tests/r01a-host/src/r_w25_vfs_links.rs",
                "impl pin prologue",
            ),
        ] {
            let text = read_anchor(path);
            assert!(
                text.contains("w25-fsync-dir")
                    || text.contains("w25fsd")
                    || text.contains("fsync-dir"),
                "F-W25VL-REV-1 unhealed: {surface} does not name the \
                 w25-fsync-dir measured-object precedent"
            );
        }
    }

    /// F-W25VL-REV-2 (nn): the doc's rnm leg + the TRACK-U row
    /// record "both old names answer -ENOENT -- b via open, s
    /// via readlink (en=2)". Fabricated: exactly ONE name was
    /// renamed (b -> c); s still exists pointing at a, so
    /// readlink(s) returns the target bytes, never ENOENT. The
    /// persona probes only `open(b)` (init.c) and the mark's
    /// `en=2` is that single probe's errno magnitude. FIXED:
    /// the surfaces name the single b-name open probe.
    #[test]
    fn defect_n_w25vl_rev2_rnm_enoent_fabricated() {
        // Premise: only one rename happened and the only
        // post-rename probe is open(b).
        let init = read_anchor(INIT_C);
        assert!(
            init.contains("w25vl_rename(W25VL_B, W25VL_C)"),
            "F-2 premise gone: rename pair moved"
        );
        // FIXED: no surface claims an s-name readlink-ENOENT
        // probe; the surfaces name the single b-name open.
        let doc = read_anchor(LANE_DOC);
        assert!(
            !doc.contains("s via readlink"),
            "F-W25VL-REV-2 unhealed: doc still claims a readlink(s) probe"
        );
        let tracker = read_anchor(TRACKER);
        let row_at = tracker.find("| w25-vfs-links |").unwrap_or(0);
        assert!(row_at != 0, "TRACK-U row missing");
        let row = &tracker[row_at..tracker.len().min(row_at + 9000)];
        assert!(
            !row.contains("both old names -ENOENT"),
            "F-W25VL-REV-2 unhealed: TRACK-U row still claims the pair probe"
        );
    }

    /// F-W25VL-REV-3 (nn): the doc's sym/rlk literals are
    /// falsified -- `symlink("w25vl-a.txt", "/mnt/w25vl-s")` +
    /// `readlink("/mnt/w25vl-s", ...)`; the persona passes
    /// ("/mnt/w25vl-a.txt", "/mnt/w25vl-s.txt") and the wire's
    /// own `rlk n=16` proves the 16-byte absolute target (a
    /// relative "w25vl-a.txt" target is 11 bytes). FIXED: the
    /// doc names the real paths.
    #[test]
    fn defect_n_w25vl_rev3_sym_rlk_literals_falsified() {
        // Premise: the persona's real paths.
        let init = read_anchor(INIT_C);
        assert!(
            init.contains("w25vl_symlink(W25VL_A, W25VL_S)"),
            "F-3 premise gone: symlink call moved"
        );
        assert!(
            init.contains("\"/mnt/w25vl-s.txt\""),
            "F-3 premise gone: S path moved"
        );
        let text = read_anchor(LOG);
        assert!(text.contains("w25vl rlk n=16"), "rlk n=16 wire fact moved");
        // FIXED: the doc names the real target + link paths.
        let doc = read_anchor(LANE_DOC);
        assert!(
            doc.contains("/mnt/w25vl-s.txt"),
            "F-W25VL-REV-3 unhealed: doc still carries the fabricated path"
        );
    }

    /// F-W25VL-REV-4 (nn): the doc's disk.img geometry is
    /// falsified three ways (F-W25FS-REV-2 class): "1 MiB, 2048
    /// sectors" (the packed member is 1,114,112 B = 2,176
    /// sectors), "length 1920 sectors" (the MBR entry reads
    /// 2048), "sectors 128..2047" (the fs spans 128..2175).
    /// FIXED: the doc names the true geometry.
    #[test]
    fn defect_n_w25vl_rev4_disk_geometry_falsified() {
        // Premise: the packed member + MBR truth re-derived in
        // pack-rerun.txt.
        let rerun = read_anchor("kernel/logs/rev-w25-vfs-links/pack-rerun.txt");
        assert!(
            rerun.contains("1114112"),
            "F-4 premise gone: img size moved"
        );
        // FIXED: the doc no longer carries the three falsified
        // literals.
        let doc = read_anchor(LANE_DOC);
        assert!(
            !doc.contains("1920 sectors"),
            "F-W25VL-REV-4 unhealed: doc still claims length 1920"
        );
        assert!(
            !doc.contains("128..2047"),
            "F-W25VL-REV-4 unhealed: doc still claims sectors 128..2047"
        );
        assert!(
            !doc.contains("disk.img` (1 MiB, 2048 sectors)"),
            "F-W25VL-REV-4 unhealed: doc still claims 1 MiB / 2048 sectors"
        );
    }

    /// F-W25VL-REV-5 (nn): the TRACK-U `| w25-vfs-links |`
    /// row's pin column records the stale lane-tip measure
    /// "stage_span re-aim (4075/187/170 PT_LOAD + sha
    /// f743e005)" and its re-aim cell records "`limit: 4074 ->
    /// 4075`" -- both are the pre-union figures; the same row's
    /// own evidence cell already carries the true merged-tip
    /// figures (4076/188/171 + `35c2233c..`). FIXED: the cells
    /// record the merged-tip measure.
    #[test]
    fn defect_n_w25vl_rev5_tracku_pin_cell_stale() {
        // Premise: the merged-tip measure is true (armed cell +
        // rebuilt ELF).
        let loader = read_anchor(LOADER);
        assert!(loader.contains("limit: 4088" /* heal (integrator, w25-statx union tip): armed literal superseded 4077 -> 4079 at the statx FEATURED re-measure (174 PT_LOAD 147+16+11 = demand 191, sha d51fddaa byte-verified on the merged tree) */ /* heal (integrator, w25-statfs union tip): armed literal re-armed 4076 -> 4077 at the merged-tip FEATURED re-measure (172 PT_LOAD = demand 189, sha 088a0fa9) */ /* heal (integrator, w25-sched-affinity union tip): armed literal superseded 4080 -> 4081 at the sched-affinity FEATURED re-measure (176 PT_LOAD 149+16+11 = demand 193, sha 053fb5a0 on the merged tree) */ /* heal (integrator, corr-w25-statx union tip): armed literal superseded 4081 -> 4083 at the copy-file-range FEATURED re-measure (178 PT_LOAD 150+17+11 = demand 195, sha 22c154eb on the merged tree) */ /* heal (integrator, w25-membarrier union tip): armed literal superseded 4083 -> 4085 at the membarrier FEATURED re-measure (180 PT_LOAD 152+17+11 = demand 197, sha 2ca05d26 on the merged tree) */ /* heal (integrator, w25-handle-at union tip): armed literal superseded 4085 -> 4087 at the w25ha FEATURED re-measure (182 PT_LOAD 154+17+11 = demand 199, sha f780087f on the merged tree) */), "armed cell moved");
        let tracker = read_anchor(TRACKER);
        let row_at = tracker.find("| w25-vfs-links |").unwrap_or(0);
        assert!(row_at != 0, "TRACK-U row missing");
        let row = &tracker[row_at..tracker.len().min(row_at + 9000)];
        // FIXED: the row's pin column records the merged-tip
        // figures (demand 188 / limit 4076), not the stale
        // lane-tip 4075/187/170 + f743e005 literals.
        assert!(
            !row.contains("f743e005"),
            "F-W25VL-REV-5 unhealed: pin column still carries the lane-tip sha"
        );
        assert!(
            !row.contains("limit: 4074 -> 4075"),
            "F-W25VL-REV-5 unhealed: re-aim cell still carries the pre-union step"
        );
    }

    /// F-W25VL-REV-6 (nn): merge supersession cascade misses
    /// (F-W25FS-REV-5 class): the union re-armed `limit: 4075
    /// -> 4076` and grafted a new TRACK-U END row; on the
    /// merged tree the healed `"limit: 4088" /* heal (integrator, w25-statx union tip): armed literal superseded 4077 -> 4079 at the statx FEATURED re-measure (174 PT_LOAD 147+16+11 = demand 191, sha d51fddaa byte-verified on the merged tree) */ /* heal (integrator, w25-statfs union tip): armed literal re-armed 4076 -> 4077 at the merged-tip FEATURED re-measure (172 PT_LOAD = demand 189, sha 088a0fa9) */ /* heal (integrator, rev-w25-vfs-links union tip): armed literal superseded 4075 -> 4076 at the vfs-links FEATURED re-measure */ /* heal (integrator, w25-handle-at union tip): armed literal superseded 4085 -> 4087 at the w25ha FEATURED re-measure (182 PT_LOAD 154+17+11 = demand 199, sha f780087f on the merged tree) */` literal pins are
    /// red again (~22 files' stage_span chain asserts) and
    /// `r_rev_w10_guest_tick`'s census asserts 991 `|` rows
    /// against the live 992. FIXED: the integrator heal has
    /// re-derived the literals -- every pin that binds the
    /// ARMED cell binds `limit: 4076`, and the w10 asserted
    /// count equals the live TRACK-U `|` row count.
    #[test]
    fn defect_n_w25vl_rev6_merge_cascade_misses() {
        // (a) The armed literal moved to `limit: 4076` on this
        // merge; every foreign pin that asserts the ARMED cell
        // must bind the new literal. (Heal comments may keep
        // the old numbers verbatim in their chains -- only the
        // executable needle must move, so each file is checked
        // for the presence of the NEW literal.)
        for path in [
            "kernel/tests/r01a-host/src/r_rev_w25_cap_prctl.rs",
            "kernel/tests/r01a-host/src/r_rev_w25_fadvise.rs",
            "kernel/tests/r01a-host/src/r_rev_w25_fsync_dir.rs",
            "kernel/tests/r01a-host/src/r_rev_w25_itimer.rs",
            "kernel/tests/r01a-host/src/r_rev_w25_keyctl.rs",
            "kernel/tests/r01a-host/src/r_rev_w25_madvise.rs",
            "kernel/tests/r01a-host/src/r_rev_w25_mount_api.rs",
            "kernel/tests/r01a-host/src/r_rev_w25_mremap.rs",
            "kernel/tests/r01a-host/src/r_rev_w25_netlink_route.rs",
            "kernel/tests/r01a-host/src/r_rev_w25_ppoll.rs",
            "kernel/tests/r01a-host/src/r_rev_w25_process_vm.rs",
            "kernel/tests/r01a-host/src/r_rev_w25_scm_rights.rs",
            "kernel/tests/r01a-host/src/r_rev_w25_syncfs.rs",
            "kernel/tests/r01a-host/src/r_rev_w25_userfaultfd.rs",
            "kernel/tests/r01a-host/src/r_rev_w25_xattr.rs",
            "kernel/tests/r01a-host/src/r_corr_w25_fadvise.rs",
            "kernel/tests/r01a-host/src/r_corr_w25_fsync_dir.rs",
            "kernel/tests/r01a-host/src/r_corr_w25_itimer.rs",
            "kernel/tests/r01a-host/src/r_w25_fadvise.rs",
            "kernel/tests/r01a-host/src/r_w25_fsync_dir.rs",
            "kernel/tests/r01a-host/src/r_w25_futex.rs",
            "kernel/tests/r01a-host/src/r_w25_madvise.rs",
            "kernel/tests/r01a-host/src/r_w25_scm_rights.rs",
            "kernel/tests/r01a-host/src/r_w25_syncfs.rs",
        ] {
            let pin = read_anchor(path);
            if pin.contains("\"limit: 4075\"") {
                assert!(
                    pin.contains("\"limit: 4076\""),
                    "F-W25VL-REV-6 unhealed: {path} still binds the \
                     superseded armed literal limit: 4075"
                );
            }
        }
        // (b) The w10 pin's asserted census must equal the live
        // `|` row count of the committed TRACK-U ledger.
        let w10 = read_anchor("kernel/tests/r01a-host/src/r_rev_w10_guest_tick.rs");
        let ledger = read_anchor(TRACKER);
        let live = ledger.lines().filter(|l| l.starts_with("| ")).count();
        let asserted = w10
            .split("rows,")
            .nth(1)
            .and_then(|t| {
                t.trim_start()
                    .chars()
                    .take_while(|c| c.is_ascii_digit())
                    .collect::<String>()
                    .parse::<usize>()
                    .ok()
            })
            .unwrap_or(0);
        assert_eq!(
            asserted, live,
            "F-W25VL-REV-6 unhealed: w10 census {asserted} != live {live}"
        );
    }
}
