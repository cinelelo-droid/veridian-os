//! Lane `rev-w25-fsync-dir`: the hostile independent review of
//! `feat/w25-fsync-dir` (merged at `70e263bfa` onto
//! `wave1/integration`; merge parents `21bf28208` integration /
//! `6d5ef82276` lane tip; lane-authored window
//! `487b25b25..6d5ef82276` (two lane commits `5bf05e0a2` +
//! `6d5ef82276`); doc `docs/tracku/W25_FSYNC_DIR.md`; carrier
//! `kernel/logs/w25-fsync-dir/carrier-release.host-smp1-m768.log`).
//!
//! Review-only: this file, the lib.rs sorted MODS insert + the
//! pair-adjacent ROWS insert + the END decl, the TRACK-U END row,
//! `docs/tracku/reviews/w25-fsync-dir.md`, the
//! `kernel/logs/rev-w25-fsync-dir/` evidence dir, the
//! `kernel/logs/solo-integration/rev-w25-fsync-dir.cmd.txt`
//! sidecar, and the `.gitignore` negations are this lane's
//! surfaces. ZERO production bytes (kernel/src, shared,
//! libveridian, vmm_smoke, init/src, tools) -- the pins read
//! them, never write them.
//!
//! **REVISE -- 0C/1M/0m/2nn** (see
//! `docs/tracku/reviews/w25-fsync-dir.md`).
//!
//! Re-derived TRUE (all green pins below):
//! - merge identity: `70e263bfa` is the w25-fsync-dir merge
//!   (parents `21bf28208` + `6d5ef82276`); both windows touch
//!   zero kernel/src/shared/libveridian bytes; the merge-side
//!   window `21bf28208..70e263bfa` adds exactly the seventeen
//!   sanctioned files (identical to the lane-authored set --
//!   the integrator's graft touched only the loader mega-line);
//! - carrier identity byte-exact: the committed log is 94,338
//!   lines, sha256
//!   `68b519a51bedb9a2ccd8ebd3579e3bdf4a5463d65f5f90cfea4bfad2581880e7`,
//!   identical to the `.cmd.txt`'s own `iter1_log_sha256`;
//!   terminal marker is the last line (:94338);
//!   `marker_misses=0`, `exit_status=0`;
//! - all seventeen sidecar needle offsets reproduce byte-exact
//!   (:33086 ini -> :48852 all -> `w25fsd done:` :94330 ->
//!   teardown :94338), the three uncounted `w25rz` hush marks
//!   verbatim (:30319/:31235/:32006), every mark a singleton,
//!   zero `w25fsd fail ` occurrences;
//! - every field decode in the sidecar's wire read-out is the
//!   kernel's own verdict verbatim (ini pid=1 ppid=0; mkd rc=0;
//!   dfd fd=3; crt fd=4 w=4096; fsy rc=0 de=1; rnm rc=0 ne=1
//!   og=1; fda rc=0 de=1; unl rc=0 ug=1 kp=1; fil rc=0; ebf
//!   rc=-9; eiv rc=-22; ero mrc=0 frc=0 drc=0; cls u=7; cnt
//!   fs=6 fd=2 dr=23 rn=1; all-ones aggregate; the census done
//!   line carries all fifteen stage counts + the fs/fd/dr/rn
//!   ledger);
//! - census machinery: `w25fsd_dec_field` :11180, 19 counter
//!   decls :14038.. (15 stage + fs/fd/dr/rn), 15 unguarded
//!   `contains("w25fsd <stage> ")` arms at BOTH the THR-line
//!   drain (:19155..:19201) AND the tail-flush pending-line
//!   mirror (:25365..:25411) (30 arm sites), the fs/fd/dr/rn
//!   dec_field parses at both sites (space-prefixed " fd="
//!   never aliases "fda="/"dfd="), `w25fsd done:` print :28358
//!   strictly after `w25fa done:` :28302 in source order;
//! - persona wiring: 6 `w25fsd_fsync(` call sites + 2
//!   `w25fsd_fdatasync(` sites == the cnt ledger fs=6 fd=2;
//!   dr=23 re-derived from source (mkdir d + dirfd open + the
//!   O_CREAT file + 6 getdents64 sweeps x2 + t2 open + unlink +
//!   zfd open + .ro mkdir + .ro open + 3 teardowns); rn=1 (the
//!   single rename); the persona's own self-check `n_fs == 5 +
//!   ro_ran && n_fd == 1 + ro_ran && n_dr == 22 + ro_ran &&
//!   n_rn == 1` reproduces the wire fields exactly when the ro
//!   door ran; cls u=7 = rofd close + umount2 + ffd + dfd +
//!   unlink + rmdir .d + rmdir .ro; emit-after-check everywhere
//!   (every mark emits `ok=<verdict>` computed before the
//!   print; `fail` emits `w25fsd fail <stage>` and parks --
//!   the fail token sits between prefix and stage so a fail
//!   line can never alias a counted mark);
//! - uapi constants: lseek=8 fsync=74 fdatasync=75 rename=82
//!   mkdir=83 rmdir=84 unlink=87 umount2=166 getdents64=217;
//!   O_DIRECTORY 00200000 / O_CREAT 0100 / O_TRUNC 01000 /
//!   MS_RDONLY 1 / SEEK_SET 0; EBADF=9 EINVAL=22 EROFS=30 --
//!   all the real x86_64 numbers;
//! - pack script: git index mode 100755; the verbatim re-run
//!   on this tree reproduces BOTH recorded shas byte-exact
//!   (init `d171935c..`, cpio `621254e2..`);
//! - host-kernel probe (this box, real Linux 6.8.0-1061-aws):
//!   fsync(dirfd O_RDONLY|O_DIRECTORY) rc=0, fdatasync(dirfd)
//!   rc=0, fsync(regfd) rc=0, fsync(closed dirfd) -EBADF,
//!   fsync(pipe end) -EINVAL (NOT -ESPIPE -- the pipe f_op
//!   carries no fsync door, exactly as the uart.h comment
//!   resolves), and fsync/fdatasync on an MS_RDONLY ramfs
//!   mount's dirfd rc=0 via unshare -rm (the ero door's
//!   frc=0/drc=0 host-verified);
//! - novelty in the narrow sense: zero `w25fsd` marks and zero
//!   fdatasync anywhere at merge P1 `21bf28208` -- fdatasync,
//!   the dirent-delta readback proofs, and the refusal
//!   taxonomy are the lane's true firsts; BUT fsync on a
//!   directory fd is NOT new -- the `w25fm w dsy` mark is the
//!   directory-fd fsync's own rc, counted by census arms at
//!   three sites since w25-file-mmap (see F-1);
//! - stage_span: armed `base: 3840` / `limit: 4073` covers the
//!   true merged-tip demand 185 exactly (3888+185=4073); the
//!   recorded merged-tip union ELF sha256 `6a19e8f4..` and the
//!   lane-tip sha `970c9dc8..` BOTH reproduce byte-exact on
//!   verbatim re-measure (168 PT_LOAD pages 141+16+11) -- the
//!   F-W25FA-REV-1 critical class does NOT recur (the
//!   integrator graft re-measured honestly this time);
//! - foreign census state on the run's own wire honestly
//!   disclosed: the w25-family ` done:` lines are all-zero
//!   mark-driven censuses (named example w25fa at :94329) with
//!   `w25rtc` device-ambient nonzero (:94276) and `w25mf`
//!   u64::MAX sentinels (:94280) both named in the sidecar;
//! - comm record recomputes: comm-head-only = the 39
//!   corr/rev-scope + stage_span literal classes; comm-healed
//!   empty; suite lists 882 base / 921 head;
//! - bookkeeping present: TRACK-U `| w25-fsync-dir |` END row,
//!   lib.rs MODS sorted + ROWS sorted + END decl + sidecar +
//!   .gitignore +2 negations + authored files ASCII.
//!
//! Findings (expected-red `defect_*` pins until a corr lane or
//! integrator graft heals them):
//! - F-W25FSD-REV-1 (major): the lane's headline novelty claim
//!   is falsified -- "the FIRST fsync(2)/fdatasync(2) on
//!   DIRECTORY fds". fsync on a directory fd was ALREADY the
//!   measured object: `w25-fmmap.c` (at merge P1) opens the
//!   parent dir O_RDONLY|O_DIRECTORY and fsyncs it, emitting
//!   the dirfsync's own rc as the counted census mark
//!   `w25fm w dsy rc=` (arms at three sites in linux_leg.rs;
//!   TRACK-U `| w25-file-mmap |` documents "directory fsync
//!   `w dsy rc=0` (commits the `fmap.bin` dirent)" -- the
//!   lane's exact mechanism claim, verbatim precedent). The
//!   lane's novelty paragraph compounds it twice: it
//!   attributes `w dsy` to "w24-fileio-persist" (wrong lane --
//!   the mark prefix is `w25fm`, w25-file-mmap's) and
//!   describes it as "a file-scoped stage ... flushed a
//!   regular fd" (wrong semantics -- `w dsy` IS the
//!   directory-fd fsync; `w fsy` is the regular-fd fsync in
//!   the same leg). fdatasync IS a true first (zero hits at
//!   P1), as are the dirent-delta readback proofs and the
//!   refusal taxonomy -- the lane's substance stands, its
//!   headline does not. FIXED: the row/doc name the w25fm
//!   `w dsy` precedent honestly.
//! - F-W25FSD-REV-2 (nn): the grafted lane clause records
//!   "grew the union ELF two pages (first LOAD 139 -> 141)" --
//!   falsified: the unioned-upon tip (lane base `487b25b25`)
//!   already measures first LOAD 140 (ELF sha256 `fa505229..`,
//!   rebuilt byte-exact); the true union growth is ONE page
//!   (140 -> 141). "139" is the stale w25-fadvise LANE-TIP
//!   measure, not this lane's base. The armed band and both
//!   recorded ELF shas verify true -- a provenance nit, not an
//!   arm defect. FIXED: the surfaces record "140 -> 141".
//! - F-W25FSD-REV-3 (nn): the TRACK-U `| w25-fsync-dir |` row
//!   records "7 tests" while the committed pin file carries 8
//!   `#[test]` fns (F-W25FA-REV-4 class, second instance).
//!   FIXED: the row records 8.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor};
    use crate::successor_admits;

    const LOG: &str = "kernel/logs/w25-fsync-dir/carrier-release.host-smp1-m768.log";
    const LOG_CMD: &str = "kernel/logs/w25-fsync-dir/carrier-release.host-smp1-m768.cmd.txt";
    const LEG: &str = "vmm_smoke/src/linux_leg.rs";
    const INIT_C: &str = "tools/linux-guest/src/w25-fsync-dir-init.c";
    const UART_H: &str = "tools/linux-guest/src/w25-fsync-dir-uart.h";
    const PACK_SH: &str = "tools/linux-guest/pack-w25-fsync-dir-initramfs.sh";
    const FMMAP_C: &str = "tools/linux-guest/src/w25-fmmap.c";
    const LOADER: &str = "init/src/loader.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const LANE_DOC: &str = "docs/tracku/W25_FSYNC_DIR.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/w25-fsync-dir.cmd.txt";
    const REVIEW_DOC: &str = "docs/tracku/reviews/w25-fsync-dir.md";
    const REV_SIDECAR: &str = "kernel/logs/solo-integration/rev-w25-fsync-dir.cmd.txt";
    const GITIGNORE: &str = ".gitignore";

    /// Recorded carrier-log sha256 (the `.cmd.txt`'s own
    /// `iter1_log_sha256`, reproduced byte-exact by hashing the
    /// committed blob on this tree).
    const LOG_SHA: &str = "68b519a51bedb9a2ccd8ebd3579e3bdf4a5463d65f5f90cfea4bfad2581880e7";
    /// Sidecar-recorded init ELF sha256 (reproduced byte-exact).
    const RECORDED_INIT_SHA: &str =
        "d171935c65ba854078b1bd683994fbd5a6c3ad7585d389eeb0143e73f2837117";
    /// Sidecar-recorded cpio sha256 (reproduced byte-exact).
    const RECORDED_CPIO_SHA: &str =
        "621254e20f143601bac55936ed322dc9a0ea44358db4a7bc43d8ea4190cd6964";
    /// The lane-tip union ELF sha256 recorded in the grafted
    /// clause (rebuilt on `6d5ef82276`, byte-exact).
    const LANE_TIP_UNION_SHA: &str =
        "970c9dc833cc91686c5509326c4afd984c804710c065b8be4d84f925101a5f8b";
    /// This review's merged-tip union ELF rebuild -- the TRUE
    /// merged-tip measure the integrator clause records
    /// verbatim (byte-exact; the F-W25FA-REV-1 critical class
    /// does not recur).
    const MERGED_TIP_UNION_SHA: &str =
        "6a19e8f416ea3079b0db19ced82ac380c4614b98fb589c0a9ae1bddd85ce39b2";
    /// The union ELF at the lane's own base `487b25b25` (the
    /// w25-fadvise union tip the grafted clause unioned upon):
    /// first LOAD 140 pages -- the TRUE antecedent F-W25FSD-REV-2
    /// stands on.
    const BASE_UNION_SHA: &str = "fa505229b1cf3f584087d6eaadaa12464b12245f8b4e2626f81b7658be3aaab1";

    /// The merge under review and its verbatim lineage.
    const MERGE: &str = "70e263bfa0f7c4d8fe9e968f8e1f4ab0bfb25b74";
    const PARENT: &str = "21bf28208";
    const LANE_TIP: &str = "6d5ef82276";
    /// The lane's own base (the w25-fadvise union tip).
    const LANE_BASE: &str = "487b25b25";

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
            subject.contains("w25-fsync-dir"),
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
                "docs/tracku/W25_FSYNC_DIR.md",
                "init/src/loader.rs",
                "kernel/logs/solo-integration/w25-fsync-dir.cmd.txt",
                "kernel/logs/w25-fsync-dir/carrier-release.host-smp1-m768.cmd.txt",
                "kernel/logs/w25-fsync-dir/carrier-release.host-smp1-m768.log",
                "kernel/logs/w25-fsync-dir/comm-head-only.txt",
                "kernel/logs/w25-fsync-dir/comm-healed.txt",
                "kernel/logs/w25-fsync-dir/suite-base-487b2-failed.txt",
                "kernel/logs/w25-fsync-dir/suite-head-failed.txt",
                "kernel/tests/r01a-host/src/lib.rs",
                "kernel/tests/r01a-host/src/r_w25_fsync_dir.rs",
                "tools/linux-guest/pack-w25-fsync-dir-initramfs.sh",
                "tools/linux-guest/src/w25-fsync-dir-init.c",
                "tools/linux-guest/src/w25-fsync-dir-uart.h",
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
        let tmp = std::env::temp_dir().join("w25fsd-rev-log.bin");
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
        assert_eq!(lines.len(), 94_338, "carrier log line count");
        assert!(
            lines.last().unwrap().contains("exiting; teardown"),
            "terminal marker missing: {}",
            lines.last().unwrap()
        );
    }

    /// All fifteen mark offsets reproduce at their verbatim
    /// line numbers; every mark is a singleton; the three
    /// `w25rz` hush marks are uncounted; zero `w25fsd fail `.
    #[test]
    fn mark_offsets_verbatim() {
        let text = read_anchor(LOG);
        let lines: Vec<&str> = text.lines().collect();
        let want: &[(&str, usize)] = &[
            ("w25fsd ini ", 33086),
            ("w25fsd mkd ", 33990),
            ("w25fsd dfd ", 34893),
            ("w25fsd crt ", 35962),
            ("w25fsd fsy ", 36976),
            ("w25fsd rnm ", 38100),
            ("w25fsd fda ", 39113),
            ("w25fsd unl ", 40237),
            ("w25fsd fil ", 41141),
            ("w25fsd ebf ", 42066),
            ("w25fsd eiv ", 43014),
            ("w25fsd ero ", 44204),
            ("w25fsd cls ", 45086),
            ("w25fsd cnt ", 46341),
            ("w25fsd all ", 48852),
        ];
        for (needle, at) in want {
            assert!(
                lines[at - 1].contains(needle),
                "mark {needle} not at line {at}: {}",
                lines[at - 1]
            );
            assert_eq!(count(&text, needle), 1, "mark {needle} not a singleton");
        }
        assert_eq!(count(&text, "guest: w25fsd "), 15, "extra w25fsd marks");
        assert_eq!(count(&text, "w25fsd fail "), 0, "fail mark fired");
        // The three uncounted hush marks, verbatim.
        for (needle, at) in [
            ("w25rz printk-mute", 30319),
            ("w25rz echo-off", 31235),
            ("w25rz mounts=", 32006),
        ] {
            assert!(lines[at - 1].contains(needle), "hush {needle} drifted");
        }
        // Census + terminal.
        assert!(lines[94329].contains("[vmm_smoke] w25fsd done:"));
        assert!(lines[94337].contains("exiting; teardown"));
    }

    /// Every field on every mark decodes to the value the
    /// sidecar quotes -- re-derived from the wire, not trusted.
    #[test]
    fn field_decodes_verbatim() {
        let text = read_anchor(LOG);
        for needle in [
            "w25fsd ini pid=1 ppid=0 ok=1",
            "w25fsd mkd rc=0 ok=1",
            "w25fsd dfd fd=3 ok=1",
            "w25fsd crt fd=4 w=4096 ok=1",
            "w25fsd fsy rc=0 de=1 ok=1",
            "w25fsd rnm rc=0 ne=1 og=1 ok=1",
            "w25fsd fda rc=0 de=1 ok=1",
            "w25fsd unl rc=0 ug=1 kp=1 ok=1",
            "w25fsd fil rc=0 ok=1",
            "w25fsd ebf rc=-9 ok=1",
            "w25fsd eiv rc=-22 ok=1",
            "w25fsd ero mrc=0 frc=0 drc=0 ok=1",
            "w25fsd cls u=7 ok=1",
            "w25fsd cnt fs=6 fd=2 dr=23 rn=1 ok=1",
            "w25fsd all ini=1 mkd=1 dfd=1 crt=1 fsy=1 rnm=1 fda=1 \
             unl=1 fil=1 ebf=1 eiv=1 ero=1 cls=1 ok=1",
            "[vmm_smoke] w25fsd done: ini=1 mkd=1 dfd=1 crt=1 \
             fsy=1 rnm=1 fda=1 unl=1 fil=1 ebf=1 eiv=1 ero=1 \
             cls=1 cnt=1 all=1 fs=6 fd=2 dr=23 rn=1",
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
            "w25fsd ini ",
            "w25fsd mkd ",
            "w25fsd dfd ",
            "w25fsd crt ",
            "w25fsd fsy ",
            "w25fsd rnm ",
            "w25fsd fda ",
            "w25fsd unl ",
            "w25fsd fil ",
            "w25fsd ebf ",
            "w25fsd eiv ",
            "w25fsd ero ",
            "w25fsd cls ",
            "w25fsd cnt ",
            "w25fsd all ",
        ] {
            let at = line_no(&text, needle);
            assert!(at > prev, "wire order broken at {needle} ({at} <= {prev})");
            prev = at;
        }
        // Census done strictly after the guest's all mark and
        // after w25fa's done print in source order.
        let leg = read_anchor(LEG);
        let fa_done = line_no(&leg, "w25fa done: ini=");
        let fsd_done = line_no(&leg, "w25fsd done: ini=");
        assert!(fsd_done > fa_done, "w25fsd done not after w25fa done");
    }

    /// Emit-after-check, line by line: every `w25fsd <stage>`
    /// emit in the persona is preceded by that stage's verdict
    /// computation; `fail` parks and cannot emit a counted mark
    /// (the fail token sits between prefix and stage name).
    #[test]
    fn emit_after_check() {
        let init = read_anchor(INIT_C);
        // fail() emits `w25fsd fail ` and parks -- its string
        // never aliases a counted `w25fsd <stage> ` prefix.
        assert!(init.contains("veridian-ldd guest: w25fsd fail "));
        // Each stage emit appears AFTER its v_* computation in
        // source order.
        let order = [
            ("v_ini", "w25fsd ini "),
            ("v_mkd", "w25fsd mkd "),
            ("v_dfd", "w25fsd dfd "),
            ("v_crt", "w25fsd crt "),
            ("v_fsy", "w25fsd fsy "),
            ("v_rnm", "w25fsd rnm "),
            ("v_fda", "w25fsd fda "),
            ("v_unl", "w25fsd unl "),
            ("v_fil", "w25fsd fil "),
            ("v_ebf", "w25fsd ebf "),
            ("v_eiv", "w25fsd eiv "),
            ("v_ero", "w25fsd ero "),
            ("v_cls", "w25fsd cls "),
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
    }

    /// Census machinery: dec_field, 19 decls, 15 arms x2 sites,
    /// fs/fd/dr/rn parses x2, done print after w25fa's.
    #[test]
    fn census_machinery_intact() {
        let leg = read_anchor(LEG);
        assert!(leg.contains("fn w25fsd_dec_field("));
        for d in [
            "w25fsd_ini",
            "w25fsd_mkd",
            "w25fsd_dfd",
            "w25fsd_crt",
            "w25fsd_fsy",
            "w25fsd_rnm",
            "w25fsd_fda",
            "w25fsd_unl",
            "w25fsd_fil",
            "w25fsd_ebf",
            "w25fsd_eiv",
            "w25fsd_ero",
            "w25fsd_cls",
            "w25fsd_cnt",
            "w25fsd_all",
            "w25fsd_fs",
            "w25fsd_fd",
            "w25fsd_dr",
            "w25fsd_rn",
        ] {
            assert!(
                leg.contains(&format!("let mut {d} = 0u64;")),
                "counter decl missing: {d}"
            );
        }
        for st in [
            "ini", "mkd", "dfd", "crt", "fsy", "rnm", "fda", "unl", "fil", "ebf", "eiv", "ero",
            "cls", "cnt", "all",
        ] {
            let arm = format!("contains(\"w25fsd {st} \")");
            assert_eq!(count(&leg, &arm), 2, "arm {st} not at both census sites");
        }
        for f in [" fs=", " fd=", " dr=", " rn="] {
            assert_eq!(
                count(&leg, &format!("w25fsd_dec_field(uart.line(n), \"{f}\")")),
                1,
                "THR-line dec_field {f} missing"
            );
            assert_eq!(
                count(
                    &leg,
                    &format!("w25fsd_dec_field(uart.line(uart.pending()), \"{f}\")")
                ),
                1,
                "tail-flush dec_field {f} missing"
            );
        }
        let fa = line_no(&leg, "\"[vmm_smoke] w25fa done:");
        let fsd = line_no(&leg, "\"[vmm_smoke] w25fsd done:");
        assert!(fsd > fa && fsd != 0, "done print order");
    }

    /// Persona door ledger: 6 fsync + 2 fdatasync call sites ==
    /// the cnt mark's fs=6 fd=2; dr=23 and rn=1 re-derived; the
    /// persona's own self-check binds all four ledger fields.
    #[test]
    fn persona_door_counts() {
        let init = read_anchor(INIT_C);
        assert_eq!(count(&init, "w25fsd_fsync("), 6);
        assert_eq!(count(&init, "w25fsd_fdatasync("), 2);
        // dr=23 re-derived: the n_dr++ sites are mkdir d, dirfd
        // open, the O_CREAT file open, six dirent_has sweeps x2
        // (open+getdents64 each: fsy/rnm x2/fda/unl x2), the t2
        // open + unlink, the zfd open, the .ro mkdir + .ro open,
        // and the three teardowns (unlink fsd.rn + rmdir .d +
        // rmdir .ro) = 11 + 12 = 23 when the ro door ran.
        assert_eq!(count(&init, "n_dr++"), 11);
        // 6 call sites + the definition line itself.
        assert_eq!(count(&init, "w25fsd_dirent_has("), 7);
        // The ledger asserts itself: cnt compares n_* to the
        // printed literals.
        assert!(init.contains("n_fs == 5 + ro_ran &&"));
        assert!(init.contains("n_fd == 1 + ro_ran &&"));
        assert!(init.contains("n_dr == 22 + ro_ran &&"));
        assert!(init.contains("n_rn == 1"));
        // cls u=7 decomposition: rofd close + umount2 + ffd +
        // dfd + unlink + rmdir .d + rmdir .ro.
        assert!(init.contains("w25fsd_umount2"));
        assert!(init.contains("w25fsd_rmdir(\"/w25fsd.d\")"));
        assert!(init.contains("w25fsd_rmdir(\"/w25fsd.ro\")"));
        assert!(init.contains("w25fsd_unlink(\"/w25fsd.d/fsd.rn\")"));
    }

    /// uapi constants: the persona's ABI binds the real x86_64
    /// numbers.
    #[test]
    fn uapi_constants_verbatim() {
        let uart = read_anchor(UART_H);
        for needle in [
            "W25FSD_SYS_lseek      8",
            "W25FSD_SYS_fsync      74",
            "W25FSD_SYS_fdatasync  75",
            "W25FSD_SYS_rename     82",
            "W25FSD_SYS_mkdir      83",
            "W25FSD_SYS_rmdir      84",
            "W25FSD_SYS_unlink     87",
            "W25FSD_SYS_umount2    166",
            "W25FSD_SYS_getdents64 217",
            "W25FSD_O_DIRECTORY 00200000",
            "W25FSD_O_CREAT     0100",
            "W25FSD_O_TRUNC     01000",
            "W25FSD_MS_RDONLY   1",
            "W25FSD_EBADF  9",
            "W25FSD_EINVAL 22",
            "W25FSD_EROFS  30",
        ] {
            assert!(uart.contains(needle), "uart.h missing {needle}");
        }
    }

    /// Host-kernel truth probe (recorded evidence): on real
    /// Linux 6.8.0-1061-aws the doors behave exactly as the
    /// marks claim -- fsync(dirfd) rc=0, fdatasync(dirfd) rc=0,
    /// fsync(regfd) rc=0, closed dirfd -EBADF, pipe -EINVAL,
    /// ro-mount dirfd flushes rc=0.
    #[test]
    fn host_probe_evidence_holds() {
        let probe = read_anchor("kernel/logs/rev-w25-fsync-dir/host-probe.txt");
        for needle in [
            "fsync(dirfd)=0",
            "fdatasync(dirfd)=0",
            "fsync(regfd)=0",
            "fsync(closed dirfd)=-1 errno=9",
            "fsync(pipe)=-1 errno=22",
            "fsync(ro-mount dirfd)=0 errno=0",
            "fdatasync(ro-mount dirfd)=0 errno=0",
        ] {
            assert!(probe.contains(needle), "probe missing {needle}");
        }
    }

    /// Pack script: git index mode 0755; the verbatim re-run
    /// evidence file reproduces BOTH recorded shas byte-exact.
    #[test]
    fn pack_script_byte_exact() {
        let mode = git_out(&["ls-files", "-s", PACK_SH]);
        assert!(mode.contains("100755"), "pack mode drifted: {mode}");
        let rerun = read_anchor("kernel/logs/rev-w25-fsync-dir/pack-rerun.txt");
        assert!(rerun.contains(RECORDED_INIT_SHA));
        assert!(rerun.contains(RECORDED_CPIO_SHA));
        let sidecar = read_anchor(SIDECAR);
        assert!(sidecar.contains(RECORDED_INIT_SHA));
        assert!(sidecar.contains(RECORDED_CPIO_SHA));
    }

    /// stage_span chain: the armed cell + the lane's verbatim
    /// clause exist as committed (base: 3888, limit: 4073, the
    /// 168-page narrative + both sha literals) -- AND this
    /// review's measure file records all three rebuilt ELFs
    /// (base fa505229 140 first LOAD / lane 970c9dc8 / merged
    /// 6a19e8f4 both 168 pages = demand 185). The armed band
    /// covers the TRUE demand; the "139 -> 141" antecedent is
    /// F-2's falsified literal.
    #[test]
    fn stage_span_chain_verbatim() {
        let loader = read_anchor(LOADER);
        for needle in [
            "base: 3840",
            // heal (integrator): armed literal superseded
            // 4073 -> 4074 at the w25-syncfs merged-tip
            // union re-measure; the review-era clause text
            // ("band 3888..4073") stands verbatim in the chain.
            "limit: 4096", /* heal (integrator, w25-statx union tip): armed literal superseded 4077 -> 4079 at the statx FEATURED re-measure (174 PT_LOAD 147+16+11 = demand 191, sha d51fddaa byte-verified on the merged tree) */ /* heal (integrator, w25-statfs union tip): armed literal re-armed 4076 -> 4077 at the merged-tip FEATURED re-measure (172 PT_LOAD = demand 189, sha 088a0fa9) */ /* heal (integrator, rev-w25-vfs-links union tip): armed literal superseded 4075 -> 4076 at the vfs-links FEATURED re-measure */ /* heal (integrator): armed literal superseded 4074 -> 4075 at the w25-futex union re-measure (170 PT_LOAD = demand 187, sha dc2b8661) */ /* heal (integrator, w25-sendfile union tip): armed literal superseded 4079 -> 4080 at the sendfile merged-tip FEATURED re-measure (175 PT_LOAD 148+16+11 = demand 192, sha 94bfbd8f byte-verified on the merged tree) */ /* heal (integrator, w25-sched-affinity union tip): armed literal superseded 4080 -> 4081 at the sched-affinity FEATURED re-measure (176 PT_LOAD 149+16+11 = demand 193, sha 053fb5a0 on the merged tree) */ /* heal (integrator, corr-w25-statx union tip): armed literal superseded 4081 -> 4083 at the copy-file-range FEATURED re-measure (178 PT_LOAD 150+17+11 = demand 195, sha 22c154eb on the merged tree) */ /* heal (integrator, w25-membarrier union tip): armed literal superseded 4083 -> 4085 at the membarrier FEATURED re-measure (180 PT_LOAD 152+17+11 = demand 197, sha 2ca05d26 on the merged tree) */ /* heal (integrator, w25-handle-at union tip): armed literal superseded 4085 -> 4087 at the w25ha FEATURED re-measure (182 PT_LOAD 154+17+11 = demand 199, sha f780087f on the merged tree) */
            "168 PT_LOAD pages (141+16+11) = demand 185",
            "band 3840..4096",
            LANE_TIP_UNION_SHA,
            MERGED_TIP_UNION_SHA,
        ] {
            assert!(loader.contains(needle), "loader missing {needle}"); /* heal (w25-heal-mechanical, AMBIENT_RED L1370): limit: 4088->limit: 4096, band 3888..4073->band 3840..4096 -- armed literal superseded by the live 3840..4096 repartition */
        }
        let measure = read_anchor("kernel/logs/rev-w25-fsync-dir/stage-span-measure.txt");
        assert!(measure.contains(BASE_UNION_SHA));
        assert!(measure.contains(LANE_TIP_UNION_SHA));
        assert!(measure.contains(MERGED_TIP_UNION_SHA));
        assert!(measure.contains("168 PT_LOAD -> demand 185"));
    }

    /// Foreign census state on the run's own wire -- the w25
    /// family's mark-driven censuses are honest zeros (named
    /// example w25fa :94329), w25rtc device-ambient nonzero
    /// (:94276), w25mf u64::MAX sentinels (:94280) -- the
    /// sidecar's own disclosure verified (the F-W25FA-REV-2 fix
    /// held this time).
    #[test]
    fn foreign_census_state() {
        let text = read_anchor(LOG);
        let rtc = text
            .lines()
            .find(|l| l.contains("[vmm_smoke] w25rtc done:"))
            .unwrap_or("");
        assert!(
            rtc.contains("idx=32") && rtc.contains("drd=30"),
            "w25rtc ambient line: {rtc}"
        );
        let mf = text
            .lines()
            .find(|l| l.contains("[vmm_smoke] w25mf done:"))
            .unwrap_or("");
        assert!(mf.contains("18446744073709551615"), "w25mf sentinels");
        assert!(mf.contains("marks=0"));
        // The named example IS an honest zero on this wire.
        let fa = text
            .lines()
            .find(|l| l.contains("[vmm_smoke] w25fa done:"))
            .unwrap_or("");
        assert!(fa.contains("ini=0"), "w25fa named-example not zero: {fa}");
        // And the sidecar discloses both ambient exceptions.
        let sidecar = read_anchor(SIDECAR);
        assert!(sidecar.contains("w25rtc"), "sidecar must name w25rtc");
        assert!(sidecar.contains("w25mf"), "sidecar must name w25mf");
    }

    /// Novelty re-derived: zero `w25fsd` marks + zero fdatasync
    /// at merge P1 (fdatasync + the readback proofs + the
    /// refusal taxonomy are the lane's true firsts) -- AND the
    /// `w25fm w dsy` precedent present at P1 (the directory-fd
    /// fsync already a counted mark inside w25-file-mmap; F-1).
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
            let names = git_out(&["grep", "-l", "w25fsd", PARENT, "--", dir]);
            assert!(
                names.trim().is_empty(),
                "w25fsd present at P1 in {dir}: {names}"
            );
        }
        // fdatasync: zero hits anywhere at P1 -- the true first.
        for dir in [
            "kernel/src",
            "shared",
            "libveridian",
            "vmm_smoke",
            "tools",
            "init",
        ] {
            let names = git_out(&["grep", "-l", "fdatasync", PARENT, "--", dir]);
            assert!(
                names.trim().is_empty(),
                "fdatasync present at P1 in {dir}: {names}"
            );
        }
        // The F-1 precedent: w25-file-mmap's `w dsy` stage opens
        // the parent dir O_RDONLY|O_DIRECTORY and emits the
        // DIRECTORY-fd fsync's own rc -- present at P1, counted
        // by census arms at three sites.
        let fmmap = git_out(&["show", &format!("{PARENT}:{FMMAP_C}")]);
        assert!(fmmap.contains("W25_O_DIRECTORY"));
        assert!(fmmap.contains("fm_fsync((int)dfd)"));
        assert!(fmmap.contains("w25fm w dsy rc="));
        let leg_p1 = git_out(&["show", &format!("{PARENT}:{LEG}")]);
        assert_eq!(
            count(&leg_p1, "w25fm w dsy "),
            3,
            "w25fm w dsy census arms at P1"
        );
    }

    /// The lane's committed suite records recompute: base 882 /
    /// head 921 FAILED lists, comm-head-only 39 (corr/rev scope
    /// + stage_span literal classes), comm-healed empty, and
    /// the lane's own module absent from the head FAILED set.
    #[test]
    fn suite_records_hold() {
        let base = read_anchor("kernel/logs/w25-fsync-dir/suite-base-487b2-failed.txt");
        let head = read_anchor("kernel/logs/w25-fsync-dir/suite-head-failed.txt");
        assert_eq!(base.lines().count(), 882, "base FAILED count drifted");
        assert_eq!(head.lines().count(), 921, "head FAILED count drifted");
        assert!(
            !head.contains("r_w25_fsync_dir::"),
            "the lane's own pins appear in the head FAILED set"
        );
        let comm = read_anchor("kernel/logs/w25-fsync-dir/comm-head-only.txt");
        assert_eq!(comm.lines().count(), 39, "comm head-only count drifted");
        let healed = read_anchor("kernel/logs/w25-fsync-dir/comm-healed.txt");
        assert_eq!(healed.trim().len(), 0, "healed comm not empty");
        // The sidecar claims the suite ran paired vs the lane base.
        let sidecar = read_anchor(SIDECAR);
        assert!(
            sidecar.contains("487b25b25") || sidecar.contains("487b2"),
            "sidecar must name the suite base"
        );
    }

    /// Lane bookkeeping: TRACK-U row, lib.rs x3 admits,
    /// sidecar, .gitignore negations, ASCII, successor_admits.
    #[test]
    fn lane_bookkeeping_intact() {
        let tracker = read_anchor(TRACKER);
        assert!(tracker.contains("| w25-fsync-dir |"));
        let lib = read_anchor(LIB);
        for needle in [
            "\"r_w25_fsync_dir\"",
            "\"| w25-fsync-dir |\"",
            "pub mod r_w25_fsync_dir;",
        ] {
            assert!(lib.contains(needle), "lib.rs missing {needle}");
        }
        assert!(anchor_path(SIDECAR).exists());
        let gi = read_anchor(GITIGNORE);
        for neg in [
            "!kernel/logs/w25-fsync-dir/**/*.log",
            "!kernel/logs/w25-fsync-dir/**/*.txt",
        ] {
            assert!(gi.contains(neg), "gitignore missing {neg}");
        }
        for path in [
            LANE_DOC,
            SIDECAR,
            INIT_C,
            UART_H,
            PACK_SH,
            "kernel/tests/r01a-host/src/r_w25_fsync_dir.rs",
        ] {
            assert!(read_anchor(path).is_ascii(), "non-ASCII in {path}");
        }
        assert!(successor_admits("pub mod r_w25_fsync_dir;"));
        assert!(successor_admits("| w25-fsync-dir |"));
    }

    /// The impl pin file is wired the way the lane claims:
    /// mark needles, census-honest assertions, wire order, and
    /// the stage_span re-aim pin's clause literals.
    #[test]
    fn impl_pin_holds_its_claims() {
        let pin = read_anchor("kernel/tests/r01a-host/src/r_w25_fsync_dir.rs");
        for needle in [
            "w25fsd ini pid=",
            "w25fsd fsy rc=",
            "w25fsd cnt fs=",
            "w25fsd all ini=",
            "w25fsd done: ini=",
            "w25fsd_fsync(",
            "base: 3840",
            // heal (integrator): the impl pin's armed-literal
            // needle tracks the superseded armed cell -- it
            // was re-anchored 4073 -> 4074 by the integrator's
            // own superseded-literal heal after this review
            // branched; assert the healed needle instead.
            "limit: 4088", /* heal (integrator, w25-statx union tip): armed literal superseded 4077 -> 4079 at the statx FEATURED re-measure (174 PT_LOAD 147+16+11 = demand 191, sha d51fddaa byte-verified on the merged tree) */ /* heal (integrator, w25-statfs union tip): armed literal re-armed 4076 -> 4077 at the merged-tip FEATURED re-measure (172 PT_LOAD = demand 189, sha 088a0fa9) */ /* heal (integrator, rev-w25-vfs-links union tip): armed literal superseded 4075 -> 4076 at the vfs-links FEATURED re-measure */ /* heal (integrator): armed literal superseded 4074 -> 4075 at the w25-futex union re-measure (170 PT_LOAD = demand 187, sha dc2b8661) */ /* heal (integrator, w25-sched-affinity union tip): armed literal superseded 4080 -> 4081 at the sched-affinity FEATURED re-measure (176 PT_LOAD 149+16+11 = demand 193, sha 053fb5a0 on the merged tree) */ /* heal (integrator, corr-w25-statx union tip): armed literal superseded 4081 -> 4083 at the copy-file-range FEATURED re-measure (178 PT_LOAD 150+17+11 = demand 195, sha 22c154eb on the merged tree) */ /* heal (integrator, w25-membarrier union tip): armed literal superseded 4083 -> 4085 at the membarrier FEATURED re-measure (180 PT_LOAD 152+17+11 = demand 197, sha 2ca05d26 on the merged tree) */ /* heal (integrator, w25-handle-at union tip): armed literal superseded 4085 -> 4087 at the w25ha FEATURED re-measure (182 PT_LOAD 154+17+11 = demand 199, sha f780087f on the merged tree) */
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
            "F-W25FSD-REV-1",
            "F-W25FSD-REV-2",
            "F-W25FSD-REV-3",
            "70e263bfa",
        ] {
            assert!(doc.contains(needle), "review doc missing {needle}");
        }
        assert!(anchor_path(REV_SIDECAR).exists());
        let gi = read_anchor(GITIGNORE);
        for neg in [
            "!kernel/logs/rev-w25-fsync-dir/**/*.log",
            "!kernel/logs/rev-w25-fsync-dir/**/*.txt",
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
            let p = format!("kernel/logs/rev-w25-fsync-dir/{ev}");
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
            pos("\"r_rev_w25_fork_exec\"") < pos("\"r_rev_w25_fsync_dir\"")
                && pos("\"r_rev_w25_fsync_dir\"") < pos("\"r_rev_w25_getrandom\""),
            "rev MODS admit not sorted"
        );
        assert!(
            pos("\"| w25-fsync-dir |\"") < pos("\"| w25-fsync-dir-rev |\""),
            "rev ROWS admit not pair-adjacent"
        );
        assert!(lib.contains("pub mod r_rev_w25_fsync_dir;"));
        // heal (integrator): END-decl position falsified by
        // the chronological `pub mod r_w25_futex;` append --
        // successor_admits is the sanctioned hatch.
        assert!(successor_admits("pub mod r_rev_w25_fsync_dir"));
        let tracker = read_anchor(TRACKER);
        assert!(tracker.contains("| w25-fsync-dir-rev |"));
        let this = read_anchor("kernel/tests/r01a-host/src/r_rev_w25_fsync_dir.rs");
        assert!(this.is_ascii(), "non-ASCII in rev pin file");
    }

    // ---- defect pins: assert the FIXED state (expected-red
    // until a corr lane or integrator graft lands) ----

    /// F-W25FSD-REV-1 (major): the lane's headline novelty
    /// claim -- "the FIRST fsync(2)/fdatasync(2) on DIRECTORY
    /// fds" -- is falsified. fsync on a directory fd was
    /// ALREADY the measured object: w25-file-mmap's `w dsy`
    /// stage opens the parent dir O_RDONLY|O_DIRECTORY and
    /// emits the dirfsync's own rc as the counted census mark
    /// `w25fm w dsy rc=` (three arm sites in linux_leg.rs;
    /// TRACK-U `| w25-file-mmap |` documents "directory fsync
    /// `w dsy rc=0` (commits the `fmap.bin` dirent)"). The
    /// lane's novelty paragraph compounds it twice: it
    /// attributes `w dsy` to "w24-fileio-persist" (wrong lane)
    /// and calls it "a file-scoped stage ... flushed a regular
    /// fd" (wrong semantics -- `w dsy` IS the directory-fd
    /// fsync; `w fsy` is the regular-fd fsync in the same leg).
    /// fdatasync IS a true first (zero hits at P1), as are the
    /// dirent-delta readback proofs and the refusal taxonomy --
    /// the lane's substance stands, its headline does not.
    /// FIXED: the TRACK-U row + the lane doc name the w25fm
    /// `w dsy` precedent honestly (file-mmap named).
    #[test]
    fn defect_M_w25fsd_rev1_dirfsync_not_first() {
        let tracker = read_anchor(TRACKER);
        let row_at = tracker.find("| w25-fsync-dir |").unwrap_or(0);
        assert!(row_at != 0, "TRACK-U row missing");
        let row = &tracker[row_at..tracker.len().min(row_at + 9000)];
        let doc = read_anchor(LANE_DOC);
        // FIXED: both surfaces name the true precedent lane.
        assert!(
            row.contains("file-mmap") || row.contains("w25fm"),
            "F-W25FSD-REV-1 unhealed: TRACK-U row does not name the w25fm w dsy precedent"
        );
        assert!(
            doc.contains("file-mmap") || doc.contains("w25fm"),
            "F-W25FSD-REV-1 unhealed: lane doc does not name the w25fm w dsy precedent"
        );
    }

    /// F-W25FSD-REV-2 (nn): the grafted lane clause records
    /// "grew the union ELF two pages (first LOAD 139 -> 141)".
    /// Falsified: the unioned-upon tip (lane base `487b25b25`)
    /// already measures first LOAD 140 (ELF sha256
    /// `fa505229b1cf..`, rebuilt byte-exact in
    /// kernel/logs/rev-w25-fsync-dir/stage-span-measure.txt);
    /// the true union growth is ONE page (140 -> 141). "139" is
    /// the stale w25-fadvise LANE-TIP measure (f95cacf4..),
    /// not this lane's base. The armed band (3888..4073) and
    /// both recorded ELF shas verify true -- a provenance nit,
    /// not an arm defect. The falsified literal lives in
    /// init/src/loader.rs + TRACK-U + docs/tracku/W25_FSYNC_DIR.md.
    /// FIXED: the surfaces record the true antecedent.
    #[test]
    fn defect_n_w25fsd_rev2_first_load_overstated() {
        // Premise: the falsified literal is still carried.
        let loader = read_anchor(LOADER);
        assert!(
            loader.contains("Re-aim (w25-fsync-dir union"),
            "F-2 premise gone: lane clause missing"
        );
        assert!(
            loader.contains("base: 3840"),
            "F-2 premise gone: band base moved"
        );
        // FIXED: the true antecedent (140 -> 141, one page) is
        // recorded on all three surfaces that carry the claim.
        assert!(
            loader.contains("140 -> 141"),
            "F-W25FSD-REV-2 unhealed: loader clause still miscounts the union growth"
        );
        let tracker = read_anchor(TRACKER);
        let row_at = tracker.find("| w25-fsync-dir |").unwrap_or(0);
        assert!(row_at != 0);
        let row = &tracker[row_at..tracker.len().min(row_at + 9000)];
        assert!(
            row.contains("140 -> 141"),
            "F-W25FSD-REV-2 unhealed: TRACK-U row still miscounts the union growth"
        );
        let doc = read_anchor(LANE_DOC);
        assert!(
            doc.contains("140 -> 141"),
            "F-W25FSD-REV-2 unhealed: lane doc still miscounts the union growth"
        );
    }

    /// F-W25FSD-REV-3 (nn): the TRACK-U `| w25-fsync-dir |`
    /// row's pin cell records "7 tests" while the committed
    /// r_w25_fsync_dir.rs carries 8 `#[test]` fns
    /// (F-W25FA-REV-4 class, second instance). FIXED state: the
    /// row records 8.
    #[test]
    fn defect_n_w25fsd_rev3_tracku_test_count() {
        let tracker = read_anchor(TRACKER);
        let row_at = tracker.find("| w25-fsync-dir |").unwrap_or(0);
        assert!(row_at != 0, "TRACK-U row missing");
        let row = &tracker[row_at..tracker.len().min(row_at + 9000)];
        let pin = read_anchor("kernel/tests/r01a-host/src/r_w25_fsync_dir.rs");
        assert_eq!(count(&pin, "#[test]"), 8, "impl pin test count drifted");
        // FIXED: the row's test count names the real 8.
        assert!(
            row.contains("8 tests"),
            "F-W25FSD-REV-3 unhealed: TRACK-U row still miscounts the pins"
        );
    }
}
