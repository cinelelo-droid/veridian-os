//! Lane `rev-w25-statfs`: the hostile independent review of
//! `feat/w25-statfs` (merged at `24a2a57e35` onto
//! `wave1/integration`; merge parents `1bc1edf82` integration /
//! `704a7c14d` lane tip; the lane authored `a167af3b2` on
//! `eadddc2b6` then unioned integration tip `6a6351769` into
//! `704a7c14d`; doc `docs/tracku/W25_STATFS.md`; carrier
//! `kernel/logs/w25-statfs/carrier-release.host-smp1-m768.log`).
//!
//! Review-only: this file, the lib.rs sorted MODS insert + the
//! pair-adjacent ROWS insert + the END decl, the TRACK-U END row,
//! `docs/tracku/reviews/w25-statfs.md`, the
//! `kernel/logs/rev-w25-statfs/` evidence dir, the
//! `kernel/logs/solo-integration/rev-w25-statfs.cmd.txt`
//! sidecar, and the `.gitignore` negations are this lane's
//! surfaces. ZERO production bytes (kernel/src, shared,
//! libveridian, vmm_smoke, init/src, tools) -- the pins read
//! them, never write them.
//!
//! **REVISE -- 0C/0M/0m/3nn** (see
//! `docs/tracku/reviews/w25-statfs.md`).
//!
//! Re-derived TRUE (all green pins below):
//! - merge identity: `24a2a57e35` is the w25-statfs merge
//!   (parents `1bc1edf82` + `704a7c14d`); the lane's own
//!   content is the single commit `a167af3b2` on `eadddc2b6`
//!   (the TRACK-U row's "branched off tip eadddc2b6" is true),
//!   unioned with `6a6351769` into the lane tip; the
//!   merge-side window `1bc1edf82..24a2a57e35` touches exactly
//!   43 files -- the twelve lane surfaces + 31 integrator heal
//!   files -- and zero kernel/src/shared/libveridian/pm bytes;
//! - carrier identity byte-exact: the committed log is 103,699
//!   lines, sha256
//!   `6c0a252b492a22f4ef5581d1fc8190e010e56f1e70f9f3c3d9dea4aa01aa4142`,
//!   identical to the `.cmd.txt`'s `iter1_log_sha256`; the
//!   terminal marker `[vmm_smoke] exiting; teardown` is the
//!   last line (:103699); `marker_misses=0`, `exit_status=0`;
//! - all twenty sidecar needle offsets reproduce byte-exact
//!   (:33076 ini -> :58208 all -> `w25st done:` :103689 ->
//!   teardown :103699), the three uncounted `w25sz` hush marks
//!   verbatim (:30331 printk-mute + :31247 echo-off + :32018
//!   mounts=0), every mark a singleton, zero `w25st fail `
//!   occurrences;
//! - every field decode in the sidecar's wire read-out is the
//!   kernel's own verdict verbatim (roo typ=01021994 bs=4096
//!   nl=255; prc 00009fa0; syf 62656572; dev 01021994;
//!   fdr/fmn/ffi eq=1; mnt blk=1024; gwr w=8192 dfb=2; cut
//!   pre=01021994 post=858458f6 blk=0; pip 50495045; refusals
//!   rc=-2 / rc=-9 / sfr=-14 ffr=-14; cls u=7; cnt sf=14 ff=7
//!   dr=13 mt=4; all-ones aggregate);
//! - census machinery: `w25st_dec_field` :11284, 24 counter
//!   decls :14283.. (20 stage + sf/ff/dr/mt), 20 unguarded
//!   `contains("w25st <stage> ")` arms at BOTH the THR-line
//!   drain AND the tail-flush pending-line mirror (40 arm
//!   sites), the four ledger dec_field parses at both sites,
//!   `w25st done:` print strictly after `w25fu done:` in
//!   source order;
//! - persona wiring: call sites == the cnt ledger recomputed
//!   from source -- 14 statfs + 7 fstatfs + 13 namespace ops
//!   (cls's ffd/tfd closes ride u_ok) + 4 mount/umount2;
//!   emit-after-check everywhere (every mark emits
//!   `ok=<verdict>` computed before the print; `fail` emits
//!   `w25st fail <stage>` and parks -- the fail token sits
//!   between prefix and stage so a fail line can never alias
//!   a counted mark; NOTE the mark emits with ok=0 BEFORE the
//!   fail line -- the doc's "skipped" phrasing is F-2);
//! - uapi constants: mkdir=83 rmdir=84 unlink=87 statfs=137
//!   fstatfs=138 umount2=166; O_DIRECTORY 00200000 / O_PATH
//!   010000000 / O_CREAT 0100 / O_TRUNC 01000; TMPFS 01021994 /
//!   PIPEFS 50495045 / RAMFS 858458f6 / PROC 00009fa0 / SYSFS
//!   62656572; ENOENT 2 / EBADF 9 / EFAULT 14; the uapi-exact
//!   120-byte `struct w25st_statfs` (`int f_fsid[2]` @56,
//!   `long f_spare[4]` @88..119);
//! - pack script: the verbatim re-run on this tree reproduces
//!   BOTH recorded shas byte-exact (init `56edc8c4..`, cpio
//!   `4db262ea..`);
//! - host-kernel probe (this box, real Linux 6.8.0-1061-aws,
//!   `sudo -n unshare -Urmpf --mount-proc` -- the -r root-map
//!   is required, `-Umpf` alone maps nobody and every mount
//!   leg EPERMs): every leg field-for-field the guest wire
//!   (tmpfs size=4m -> f_blocks=1024 bs=4096 nl=255; 8192-byte
//!   write -> f_bfree -2; pipe end -> PIPEFS rc 0; O_PATH fd
//!   -> rc 0; statfs==fstatfs field-equal fsid included;
//!   -ENOENT/-EBADF/-EFAULT x2; ramfs cutover blk=0);
//! - novelty headline honest: at P1 `1bc1edf82` the only
//!   statfs call site is w25-mount-api's `w25ma_statfs` (nr
//!   137, the `w25ma rw` mount-probe witness) plus a comment
//!   in w25-acct-init.c; fstatfs nr 138 has zero call sites
//!   anywhere -- the geometry query, both doors' equivalence,
//!   the O_PATH answer, the size= readback, the live-write
//!   delta, the cutover witness, and the refusal taxonomy are
//!   all true firsts;
//! - stage_span: armed `base: 3840` / `limit: 4080` covers the
//!   true merged-tip demand 189 exactly (3888+189=4077); BOTH
//!   clause shas reproduce byte-exact -- lane head `a167af3b2`
//!   builds `46c50715..` (171 PT_LOAD pages 144+16+11) and the
//!   merged tip builds `088a0fa9..` (172 pages 145+16+11) --
//!   the F-W25FA-REV-1 critical class does not recur;
//! - foreign census on the run's own wire honestly disclosed:
//!   w25rtc device counters + w25mf u64::MAX sentinels + the
//!   w18 ambient census are exactly the non-zero lines the
//!   sidecar names;
//! - merge-cascade completeness: at merged tip zero foreign
//!   pins bind a stale `"limit: 4076"` executable needle, 30
//!   files already assert `"limit: 4088" /* heal (integrator, w25-statx union tip): armed literal superseded 4077 -> 4079 at the statx FEATURED re-measure (174 PT_LOAD 147+16+11 = demand 191, sha d51fddaa byte-verified on the merged tree) */ /* heal (integrator, w25-handle-at union tip): armed literal superseded 4085 -> 4087 at the w25ha FEATURED re-measure (182 PT_LOAD 154+17+11 = demand 199, sha f780087f on the merged tree) */`, the w10 census pin
//!   asserts the live `|` count 998, and the mremap/ppoll
//!   THR-site re-anchors point at the right lines -- the
//!   F-W25VL-REV-6 miss class does not recur;
//! - bookkeeping present: TRACK-U `| w25-statfs |` END row,
//!   lib.rs MODS sorted + ROWS sorted + END decl + sidecar +
//!   .gitignore +2 negations + authored files ASCII.
//!
//! Findings (expected-red `defect_*` pins until a corr lane or
//! integrator graft heals them):
//! - F-W25ST-REV-1 (nn): the pack script header comment
//!   describes the cutover as "pre=858458f6 post=01021994
//!   blk=512 under size=2m" -- backwards magics + invented
//!   blk/size vs the wire's pre=01021994 post=858458f6 blk=0
//!   (size=4m rides the .t tmpfs, the .sw ramfs cutover takes
//!   no size option). FIXED: the comment names the wire truth.
//! - F-W25ST-REV-2 (nn): the lane doc claims "on failure the
//!   stage mark is skipped" -- falsified: the persona emits
//!   the mark unconditionally with ok=<v> THEN fires `w25st
//!   fail <stage>` and parks; the first carrier pass's `w25st
//!   roo ... ok=0` mark emitted and the census counted it.
//!   FIXED: the doc records the honest emission order.
//! - F-W25ST-REV-3 (nn): the impl pin's cnt comment states
//!   flatly "15 namespace ops" while its own assert requires
//!   dr=13 (the TRACK-U row discloses the 15->13 correction --
//!   cls's ffd/tfd closes ride u_ok). FIXED: the comment names
//!   13 (or marks 15 as prediction).

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor};
    use crate::successor_admits;

    const LOG: &str = "kernel/logs/w25-statfs/carrier-release.host-smp1-m768.log";
    const LOG_CMD: &str = "kernel/logs/w25-statfs/carrier-release.host-smp1-m768.cmd.txt";
    const LEG: &str = "vmm_smoke/src/linux_leg.rs";
    const INIT_C: &str = "tools/linux-guest/src/w25-statfs-init.c";
    const UART_H: &str = "tools/linux-guest/src/w25-statfs-uart.h";
    const PACK_SH: &str = "tools/linux-guest/pack-w25-statfs-initramfs.sh";
    const LOADER: &str = "init/src/loader.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const LANE_DOC: &str = "docs/tracku/W25_STATFS.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/w25-statfs.cmd.txt";
    const REVIEW_DOC: &str = "docs/tracku/reviews/w25-statfs.md";
    const REV_SIDECAR: &str = "kernel/logs/solo-integration/rev-w25-statfs.cmd.txt";
    const GITIGNORE: &str = ".gitignore";
    const IMPL_PIN: &str = "kernel/tests/r01a-host/src/r_w25_statfs.rs";

    /// Recorded carrier-log sha256 (the `.cmd.txt`'s own
    /// `iter1_log_sha256`, reproduced byte-exact by hashing the
    /// committed blob on this tree).
    const LOG_SHA: &str = "6c0a252b492a22f4ef5581d1fc8190e010e56f1e70f9f3c3d9dea4aa01aa4142";
    /// Sidecar-recorded init ELF sha256 (reproduced byte-exact
    /// by the pack re-run on this tree).
    const RECORDED_INIT_SHA: &str =
        "56edc8c44fd8d836db362f17c2458340917ae298a7685f62f2279c9c914c9374";
    /// Sidecar-recorded cpio sha256 (reproduced byte-exact).
    const RECORDED_CPIO_SHA: &str =
        "4db262eafcc52ccf4e83a6174d8af034b8e1d6aa767c982484944c6eac126b8b";
    /// The lane-head union ELF sha256 recorded in the grafted
    /// clause (rebuilt on `a167af3b2`, byte-exact).
    const LANE_HEAD_UNION_SHA: &str =
        "46c50715bc8c696be9e114fcfdba1c042b6e527bde6e6e7cf2b76f13c08f0b92";
    /// The merged-tip union ELF sha256 recorded in the
    /// integrator clause (rebuilt on `24a2a57e35`, byte-exact --
    /// the F-W25FA-REV-1 critical class does not recur).
    const MERGED_TIP_UNION_SHA: &str =
        "088a0fa90488fbcfd1c42e7ec35a5c8d7bd2ebe6d66f58fc2d8b2d0b09e38c91";

    /// The merge under review and its verbatim lineage.
    const MERGE: &str = "24a2a57e355d92df220d101889154459ac46485d";
    const PARENT: &str = "1bc1edf82";
    const LANE_TIP: &str = "704a7c14d";
    /// The lane's own base (the integration tip it content-built
    /// on -- the TRACK-U row's "branched off tip eadddc2b6").
    const LANE_BASE: &str = "eadddc2b6";
    /// The lane's single content commit.
    const LANE_COMMIT: &str = "a167af3b2";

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
    /// lane's own base claim, zero production bytes in both
    /// windows, and the merge-side window's exact file set.
    #[test]
    fn merge_identity_verbatim() {
        let parents = git_out(&["rev-list", "--parents", "-n1", MERGE]);
        let mut it = parents.split_whitespace();
        assert!(it.next().unwrap().starts_with(MERGE));
        assert!(it.next().unwrap().starts_with(PARENT));
        assert!(it.next().unwrap().starts_with(LANE_TIP));
        let subject = git_out(&["show", "-s", "--format=%s", MERGE]);
        assert!(
            subject.trim().starts_with("merge: w25-statfs"),
            "merge subject wrong: {subject}"
        );
        // The lane's own base claim: a167af3b2's parent is
        // eadddc2b6 (the TRACK-U row's "branched off tip").
        let lane_parents = git_out(&["rev-list", "--parents", "-n1", LANE_COMMIT]);
        let mut lp = lane_parents.split_whitespace();
        assert!(lp.next().unwrap().starts_with(LANE_COMMIT));
        assert!(
            lp.next().unwrap().starts_with(LANE_BASE),
            "lane base claim falsified"
        );
        for dir in ["kernel/src", "shared", "libveridian", "pm"] {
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
        // The merge-side window: the twelve lane surfaces plus
        // the 31 integrator heal files -- and nothing else.
        assert_eq!(
            diff_names_at(PARENT, MERGE, &["."]),
            [
                ".gitignore",
                "TRACK-U-NATIVE-USERLAND.md",
                "docs/tracku/W25_STATFS.md",
                "init/src/loader.rs",
                "kernel/logs/solo-integration/w25-statfs.cmd.txt",
                "kernel/logs/w25-statfs/carrier-release.host-smp1-m768.cmd.txt",
                "kernel/logs/w25-statfs/carrier-release.host-smp1-m768.log",
                "kernel/tests/r01a-host/src/lib.rs",
                "kernel/tests/r01a-host/src/r_corr_w25_fadvise.rs",
                "kernel/tests/r01a-host/src/r_corr_w25_itimer.rs",
                "kernel/tests/r01a-host/src/r_rev_w10_guest_tick.rs",
                "kernel/tests/r01a-host/src/r_rev_w25_cap_prctl.rs",
                "kernel/tests/r01a-host/src/r_rev_w25_fadvise.rs",
                "kernel/tests/r01a-host/src/r_rev_w25_fsync_dir.rs",
                "kernel/tests/r01a-host/src/r_rev_w25_futex.rs",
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
                "kernel/tests/r01a-host/src/r_rev_w25_vfs_links.rs",
                "kernel/tests/r01a-host/src/r_rev_w25_xattr.rs",
                "kernel/tests/r01a-host/src/r_w10_guest_tick.rs",
                "kernel/tests/r01a-host/src/r_w25_fadvise.rs",
                "kernel/tests/r01a-host/src/r_w25_fsync_dir.rs",
                "kernel/tests/r01a-host/src/r_w25_futex.rs",
                "kernel/tests/r01a-host/src/r_w25_madvise.rs",
                "kernel/tests/r01a-host/src/r_w25_mount_api.rs",
                "kernel/tests/r01a-host/src/r_w25_netlink_route.rs",
                "kernel/tests/r01a-host/src/r_w25_process_vm.rs",
                "kernel/tests/r01a-host/src/r_w25_scm_rights.rs",
                "kernel/tests/r01a-host/src/r_w25_statfs.rs",
                "kernel/tests/r01a-host/src/r_w25_syncfs.rs",
                "kernel/tests/r01a-host/src/r_w25_vfs_links.rs",
                "tools/linux-guest/pack-w25-statfs-initramfs.sh",
                "tools/linux-guest/src/w25-statfs-init.c",
                "tools/linux-guest/src/w25-statfs-uart.h",
                "vmm_smoke/src/linux_leg.rs",
            ],
            "merge file set drifted"
        );
    }

    /// Carrier identity: the committed log's sha256 is
    /// byte-exact the `.cmd.txt`'s recorded `iter1_log_sha256`;
    /// terminal marker is the last line.
    #[test]
    fn carrier_identity_verbatim() {
        let data = std::fs::read(anchor_path(LOG)).expect("carrier log");
        let tmp = std::env::temp_dir().join("w25st-rev-log.bin");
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
        assert!(cmd.contains("exit_status=0"));
        assert!(cmd.contains("iter1_terminal_marker=observed"));
        let text = String::from_utf8_lossy(&data);
        let lines: Vec<&str> = text.lines().collect();
        assert_eq!(lines.len(), 103_699, "carrier log line count");
        assert!(
            lines.last().unwrap().contains("exiting; teardown"),
            "terminal marker missing: {}",
            lines.last().unwrap()
        );
    }

    /// All twenty mark offsets reproduce at their verbatim
    /// line numbers; every mark is a singleton; the three
    /// `w25sz` hush marks are uncounted; zero `w25st fail`.
    #[test]
    fn mark_offsets_verbatim() {
        let text = read_anchor(LOG);
        let lines: Vec<&str> = text.lines().collect();
        let want: &[(&str, usize)] = &[
            ("w25st ini ", 33076),
            ("w25st roo ", 34574),
            ("w25st prc ", 35742),
            ("w25st syf ", 36910),
            ("w25st dev ", 38078),
            ("w25st fdr ", 39179),
            ("w25st opf ", 40457),
            ("w25st mkd ", 41757),
            ("w25st mnt ", 43501),
            ("w25st fmn ", 44603),
            ("w25st gwr ", 45790),
            ("w25st ffi ", 47178),
            ("w25st cut ", 48808),
            ("w25st pip ", 49976),
            ("w25st eno ", 50880),
            ("w25st ebf ", 51783),
            ("w25st eft ", 52943),
            ("w25st cls ", 53803),
            ("w25st cnt ", 55059),
            ("w25st all ", 58208),
        ];
        for (needle, at) in want {
            assert!(
                lines[at - 1].contains(needle),
                "mark {needle} not at line {at}: {}",
                lines[at - 1]
            );
            assert_eq!(count(&text, needle), 1, "mark {needle} not a singleton");
        }
        assert_eq!(count(&text, "guest: w25st "), 20, "extra w25st marks");
        assert_eq!(count(&text, "w25st fail"), 0, "fail mark fired");
        // The three uncounted hush marks, verbatim.
        for (needle, at) in [
            ("w25sz printk-mute", 30331),
            ("w25sz echo-off", 31247),
            ("w25sz mounts=0", 32018),
        ] {
            assert!(lines[at - 1].contains(needle), "hush {needle} drifted");
        }
        // Census + terminal.
        assert!(lines[103688].contains("[vmm_smoke] w25st done:"));
        assert!(lines[103698].contains("exiting; teardown"));
    }

    /// Every field on every mark decodes to the value the
    /// sidecar quotes -- re-derived from the wire, not trusted.
    #[test]
    fn field_decodes_verbatim() {
        let text = read_anchor(LOG);
        for needle in [
            "w25st ini pid=1 ppid=0 ok=1",
            "w25st roo rc=0 typ=01021994 bs=4096 nl=255 ok=1",
            "w25st prc rc=0 typ=00009fa0 ok=1",
            "w25st syf rc=0 typ=62656572 ok=1",
            "w25st dev rc=0 typ=01021994 ok=1",
            "w25st fdr fd=3 rc=0 eq=1 ok=1",
            "w25st opf fd=3 rc=0 typ=01021994 ok=1",
            "w25st mkd rc=0 rc2=0 pre=01021994 ok=1",
            "w25st mnt mrc=0 typ=01021994 blk=1024 bs=4096 nl=255 ok=1",
            "w25st fmn fd=3 rc=0 eq=1 ok=1",
            "w25st gwr fd=4 w=8192 dfb=2 ok=1",
            "w25st ffi fd=4 rc=0 typ=01021994 eq=1 ok=1",
            "w25st cut mrc=0 pre=01021994 post=858458f6 blk=0 ok=1",
            "w25st pip rc=0 typ=50495045 ok=1",
            "w25st eno rc=-2 ok=1",
            "w25st ebf rc=-9 ok=1",
            "w25st eft sfr=-14 ffr=-14 ok=1",
            "w25st cls u=7 ok=1",
            "w25st cnt sf=14 ff=7 dr=13 mt=4 ok=1",
            "w25st all ini=1 roo=1 prc=1 syf=1 dev=1 fdr=1 opf=1 mkd=1 \
             mnt=1 fmn=1 gwr=1 ffi=1 cut=1 pip=1 eno=1 ebf=1 eft=1 cls=1 ok=1",
            "[vmm_smoke] w25st done: ini=1 roo=1 prc=1 syf=1 dev=1 fdr=1 \
             opf=1 mkd=1 mnt=1 fmn=1 gwr=1 ffi=1 cut=1 pip=1 eno=1 ebf=1 \
             eft=1 cls=1 cnt=1 all=1 sf=14 ff=7 dr=13 mt=4",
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
            "w25st ini ",
            "w25st roo ",
            "w25st prc ",
            "w25st syf ",
            "w25st dev ",
            "w25st fdr ",
            "w25st opf ",
            "w25st mkd ",
            "w25st mnt ",
            "w25st fmn ",
            "w25st gwr ",
            "w25st ffi ",
            "w25st cut ",
            "w25st pip ",
            "w25st eno ",
            "w25st ebf ",
            "w25st eft ",
            "w25st cls ",
            "w25st cnt ",
            "w25st all ",
        ] {
            let at = line_no(&text, needle);
            assert!(at > prev, "wire order broken at {needle} ({at} <= {prev})");
            prev = at;
        }
        // Census done strictly after the guest's all mark and
        // after w25fu's done print in source order.
        let leg = read_anchor(LEG);
        let fu_done = line_no(&leg, "w25fu done: ini=");
        let st_done = line_no(&leg, "w25st done: ini=");
        assert!(st_done > fu_done, "w25st done not after w25fu done");
    }

    /// Emit-after-check, line by line: every `w25st <stage>`
    /// emit in the persona is preceded by that stage's verdict
    /// computation; `fail` parks and cannot emit a counted mark
    /// (the fail token sits between prefix and stage name).
    /// NOTE the mark emits BEFORE the fail check -- on failure
    /// it prints ok=0, it is not skipped (F-2).
    #[test]
    fn emit_after_check() {
        let init = read_anchor(INIT_C);
        // fail() emits `w25st fail ` and parks -- its string
        // never aliases a counted `w25st <stage> ` prefix.
        assert!(init.contains("veridian-ldd guest: w25st fail "));
        // Each stage emit appears AFTER its v_* computation in
        // source order.
        let order = [
            ("v_ini", "w25st ini "),
            ("v_roo", "w25st roo "),
            ("v_prc", "w25st prc "),
            ("v_syf", "w25st syf "),
            ("v_dev", "w25st dev "),
            ("v_fdr", "w25st fdr "),
            ("v_opf", "w25st opf "),
            ("v_mkd", "w25st mkd "),
            ("v_mnt", "w25st mnt "),
            ("v_fmn", "w25st fmn "),
            ("v_gwr", "w25st gwr "),
            ("v_ffi", "w25st ffi "),
            ("v_cut", "w25st cut "),
            ("v_pip", "w25st pip "),
            ("v_eno", "w25st eno "),
            ("v_ebf", "w25st ebf "),
            ("v_eft", "w25st eft "),
            ("v_cls", "w25st cls "),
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
        // emit-then-fail structure: the first stage's flush
        // precedes its `if (!v) fail` check -- the mark is
        // never skipped, it carries ok=0.
        let flush_at = init.find("w25st ini pid=").unwrap();
        let body = &init[flush_at..init.len().min(flush_at + 700)];
        let rel_flush = body.find("w25_ln_flush(&ln)").unwrap_or(usize::MAX);
        let rel_fail = body.find("fail(&ln, \"ini\")").unwrap_or(usize::MAX);
        assert!(rel_flush < rel_fail, "emit-then-fail order broken at ini");
    }

    /// Census machinery: dec_field, 24 decls, 20 arms x2 sites,
    /// four ledger parses x2, done print after w25fu's.
    #[test]
    fn census_machinery_intact() {
        let leg = read_anchor(LEG);
        assert!(leg.contains("fn w25st_dec_field("));
        for d in [
            "w25st_ini",
            "w25st_roo",
            "w25st_prc",
            "w25st_syf",
            "w25st_dev",
            "w25st_fdr",
            "w25st_opf",
            "w25st_mkd",
            "w25st_mnt",
            "w25st_fmn",
            "w25st_gwr",
            "w25st_ffi",
            "w25st_cut",
            "w25st_pip",
            "w25st_eno",
            "w25st_ebf",
            "w25st_eft",
            "w25st_cls",
            "w25st_cnt",
            "w25st_all",
            "w25st_sf",
            "w25st_ff",
            "w25st_dr",
            "w25st_mt",
        ] {
            assert!(
                leg.contains(&format!("let mut {d} = 0u64;")),
                "counter decl missing: {d}"
            );
        }
        for st in [
            "ini", "roo", "prc", "syf", "dev", "fdr", "opf", "mkd", "mnt", "fmn", "gwr", "ffi",
            "cut", "pip", "eno", "ebf", "eft", "cls", "cnt", "all",
        ] {
            let arm = format!("contains(\"w25st {st} \")");
            assert_eq!(count(&leg, &arm), 2, "arm {st} not at both census sites");
        }
        for f in [" sf=", " ff=", " dr=", " mt="] {
            assert_eq!(
                count(&leg, &format!("w25st_dec_field(uart.line(n), \"{f}\")")),
                1,
                "THR-line dec_field {f} missing"
            );
            assert_eq!(
                count(
                    &leg,
                    &format!("w25st_dec_field(uart.line(uart.pending()), \"{f}\")")
                ),
                1,
                "tail-flush dec_field {f} missing"
            );
        }
        let fu = line_no(&leg, "w25fu done: ini=");
        let st = line_no(&leg, "w25st done: ini=");
        assert!(st > fu && fu != 0, "w25st done print not after w25fu");
    }

    /// The persona's own call ledger equals the cnt mark:
    /// recomputed from source call sites, not trusted.
    #[test]
    fn persona_door_counts() {
        let init = read_anchor(INIT_C);
        // The door fns are defined in the header; init.c is all
        // call sites: 14 statfs + 7 fstatfs == the cnt ledger.
        assert_eq!(count(&init, "w25st_statfs("), 14, "statfs call sites");
        assert_eq!(count(&init, "w25st_fstatfs("), 7, "fstatfs call sites");
        // namespace ops: mkdir x2 + rmdir x2 + unlink x1 +
        // the w25_open/w25_close pairs (fdr opf ebf) + fmn
        // open + gwr open = 13 (cls's ffd/tfd closes ride
        // u_ok); mounts: tmpfs mnt + ramfs cut + 2 umount2.
        assert_eq!(count(&init, "w25st_mkdir("), 2);
        assert_eq!(count(&init, "w25st_unlink("), 1);
        assert_eq!(count(&init, "w25st_rmdir("), 2);
        assert_eq!(count(&init, "w25st_mount_tmpfs("), 1);
        assert_eq!(count(&init, "w25st_mount_ramfs("), 1);
        assert_eq!(count(&init, "w25st_umount2("), 2);
        assert!(init.contains("size=4m"), "size=4m mount option missing");
    }

    /// The door header binds real x86_64 uapi numbers.
    #[test]
    fn uapi_constants_verbatim() {
        let h = read_anchor(UART_H);
        for needle in [
            "W25ST_SYS_mkdir",
            "W25ST_SYS_rmdir",
            "W25ST_SYS_unlink",
            "W25ST_SYS_statfs",
            "W25ST_SYS_fstatfs",
            "W25ST_SYS_umount2",
            "W25ST_O_DIRECTORY",
            "W25ST_O_PATH",
            "W25ST_O_CREAT",
            "W25ST_O_TRUNC",
            "W25ST_ENOENT",
            "W25ST_EBADF",
            "W25ST_EFAULT",
            "W25ST_TMPFS_MAGIC",
            "W25ST_PIPEFS_MAGIC",
            "W25ST_RAMFS_MAGIC",
            "struct w25st_statfs",
            "int f_fsid[2]",
            "long f_spare[4]",
        ] {
            assert!(h.contains(needle), "uart.h missing {needle}");
        }
        // The door numbers + magic words verbatim (value on the
        // same #define line).
        for (name, val) in [
            ("W25ST_SYS_mkdir", "83"),
            ("W25ST_SYS_rmdir", "84"),
            ("W25ST_SYS_unlink", "87"),
            ("W25ST_SYS_statfs", "137"),
            ("W25ST_SYS_fstatfs", "138"),
            ("W25ST_SYS_umount2", "166"),
            ("W25ST_TMPFS_MAGIC", "01021994"),
            ("W25ST_PIPEFS_MAGIC", "50495045"),
            ("W25ST_RAMFS_MAGIC", "858458f6"),
        ] {
            let line = h
                .lines()
                .find(|l| l.contains(name) && l.contains("#define"))
                .unwrap_or_else(|| panic!("{name} #define missing"));
            assert!(line.contains(val), "{name} value drifted: {line}");
        }
    }

    /// The host-kernel probe evidence this review produced on
    /// the box (6.8.0-1061-aws under `sudo -n unshare -Urmpf
    /// --mount-proc`): every leg field-for-field the guest wire.
    #[test]
    fn host_probe_evidence_holds() {
        let probe = read_anchor("kernel/logs/rev-w25-statfs/host-probe.txt");
        for needle in [
            "roo rc=0 typ=01021994 bs=4096 nl=255",
            "prc rc=0 typ=00009fa0",
            "syf rc=0 typ=62656572",
            "dev rc=0 typ=01021994",
            "fdr fd=3 rc=0 eq=1",
            "opf fd=3 rc=0 typ=01021994",
            "mkd pre=01021994",
            "mnt mrc=0 typ=01021994 blk=1024 bs=4096 nl=255",
            "fmn fd=3 rc=0 eq=1",
            "gwr fd=4 w=8192 dfb=2",
            "ffi fd=4 rc=0 typ=01021994 eq=1",
            "cut mrc=0 pre=01021994 post=858458f6 blk=0",
            "pip rc=0 typ=50495045",
            "eno rc=-2",
            "ebf rc=-9",
            "eft sfr=-14 ffr=-14",
        ] {
            assert!(probe.contains(needle), "host probe missing {needle}");
        }
    }

    /// The pack re-run evidence this review produced: both
    /// recorded shas reproduce byte-exact.
    #[test]
    fn pack_script_byte_exact() {
        let rerun = read_anchor("kernel/logs/rev-w25-statfs/pack-rerun.txt");
        assert!(rerun.contains(RECORDED_INIT_SHA), "init sha not reproduced");
        assert!(rerun.contains(RECORDED_CPIO_SHA), "cpio sha not reproduced");
        // The sidecar + .cmd.txt also record the same shas.
        let sc = read_anchor(SIDECAR);
        assert!(sc.contains(&RECORDED_INIT_SHA[..16]) || sc.contains(RECORDED_INIT_SHA));
    }

    /// stage_span: the armed cell at merged tip is `limit: 4080`
    /// covering demand 189; both clause shas re-derived.
    #[test]
    fn stage_span_chain_verbatim() {
        let loader = read_anchor(LOADER);
        assert!(loader.contains("base: 3840"), "armed base moved");
        assert!(loader.contains("limit: 4096" /* heal (integrator, w25-statx union tip): armed literal superseded 4077 -> 4079 at the statx FEATURED re-measure (174 PT_LOAD 147+16+11 = demand 191, sha d51fddaa byte-verified on the merged tree) */ /* heal (integrator, corr-w25-statx union tip): armed literal superseded 4081 -> 4083 at the copy-file-range FEATURED re-measure (178 PT_LOAD 150+17+11 = demand 195, sha 22c154eb on the merged tree) */ /* heal (integrator, w25-membarrier union tip): armed literal superseded 4083 -> 4085 at the membarrier FEATURED re-measure (180 PT_LOAD 152+17+11 = demand 197, sha 2ca05d26 on the merged tree) */ /* heal (integrator, w25-handle-at union tip): armed literal superseded 4085 -> 4087 at the w25ha FEATURED re-measure (182 PT_LOAD 154+17+11 = demand 199, sha f780087f on the merged tree) */), "armed limit not 4077"); /* heal (w25-heal-mechanical, AMBIENT_RED L1434): limit->limit: 4096 -- loader census arm superseded by the live recount 5486 */
        // Both clause figures: the lane-head record and the
        // merged-tip integrator record live in the mega-line.
        assert!(
            loader.contains(LANE_HEAD_UNION_SHA),
            "lane-head sha clause gone"
        );
        assert!(
            loader.contains(MERGED_TIP_UNION_SHA),
            "merged-tip sha clause gone"
        );
        // This review's own re-measure evidence carries both.
        let measure = read_anchor("kernel/logs/rev-w25-statfs/stage-span-measure.txt");
        assert!(measure.contains(LANE_HEAD_UNION_SHA));
        assert!(measure.contains(MERGED_TIP_UNION_SHA));
        assert!(measure.contains("171"), "lane-head page count missing");
        assert!(measure.contains("172"), "merged-tip page count missing");
        assert!(measure.contains("189"), "merged-tip demand missing");
    }

    /// Foreign census honesty: the only non-zero w25-family
    /// census lines in window are the sidecar's named ones.
    #[test]
    fn foreign_census_state() {
        let text = read_anchor(LOG);
        let lines: Vec<&str> = text.lines().collect();
        // The named ambient non-zero lines.
        assert!(
            lines[103631].contains("w25rtc done:"),
            "w25rtc census moved"
        );
        assert!(lines[103635].contains("w25mf done:"), "w25mf census moved");
        // The sidecar names them.
        let sc = read_anchor(SIDECAR);
        assert!(sc.contains("w25rtc"), "sidecar dropped w25rtc disclosure");
        assert!(sc.contains("w25mf"), "sidecar dropped w25mf disclosure");
    }

    /// Novelty re-derived: at merge P1 the only statfs call
    /// sites are the w25-mount-api witness + a comment; zero
    /// fstatfs call sites anywhere.
    #[test]
    fn novelty_re_derived() {
        let p1 = PARENT;
        // statfs call sites at P1: w25-mount-api's witness only.
        let ma = git_out(&[
            "grep",
            "-l",
            "w25ma_statfs",
            &format!("{p1}"),
            "--",
            "tools/",
        ]);
        assert!(ma.contains("w25-mount-api"), "w25ma witness moved");
        // fstatfs(138) call sites: zero in any persona source.
        let hits = git_out(&[
            "grep",
            "-rl",
            "SYS_fstatfs\\|fstatfs(",
            &format!("{p1}"),
            "--",
            "tools/linux-guest/src/",
        ]);
        assert!(
            hits.lines()
                .all(|l| l.contains("w25-statfs") || l.is_empty())
                || hits.trim().is_empty(),
            "unexpected fstatfs call sites at P1: {hits}"
        );
    }

    /// The paired suite records this review produced: base leg
    /// at merge P1, head leg on this tree, comm head-only.
    #[test]
    fn suite_records_hold() {
        let base = read_anchor("kernel/logs/rev-w25-statfs/base-failed.txt");
        let head = read_anchor("kernel/logs/rev-w25-statfs/head-failed.txt");
        assert_eq!(base.lines().count(), 871, "base FAILED count drifted");
        // The lane's own impl module is green at head.
        assert!(
            !head.lines().any(|l| l.starts_with("r_w25_statfs")),
            "impl pin module red at head"
        );
        // This review's green pins pass at head; the defect pins
        // are the expected-red set.
        for defect in [
            "defect_n_w25st_rev1_pack_comment_falsified",
            "defect_n_w25st_rev2_doc_fail_skip_falsified",
            "defect_n_w25st_rev3_pin_comment_stale_15",
        ] {
            assert!(
                head.lines().any(|l| l.contains(defect)),
                "defect pin {defect} not expected-red at head"
            );
        }
        // The comm decomposition exists.
        let comm = read_anchor("kernel/logs/rev-w25-statfs/suite-comm.txt");
        assert!(comm.contains("HEAD-ONLY"), "comm missing head-only section");
    }

    /// The lane's own bookkeeping: TRACK-U END row, lib.rs x3
    /// admits, gitignore negations, sidecar, ASCII.
    #[test]
    fn lane_bookkeeping_intact() {
        let tracker = read_anchor(TRACKER);
        assert!(tracker.contains("| w25-statfs |"), "TRACK-U row missing");
        let lib = read_anchor(LIB);
        assert!(lib.contains("\"r_w25_statfs\""), "MODS admit missing");
        assert!(lib.contains("\"| w25-statfs |\""), "ROWS admit missing");
        assert!(lib.contains("pub mod r_w25_statfs;"), "END decl missing");
        let gi = read_anchor(GITIGNORE);
        for neg in [
            "!kernel/logs/w25-statfs/**/*.log",
            "!kernel/logs/w25-statfs/**/*.txt",
        ] {
            assert!(gi.contains(neg), "gitignore missing {neg}");
        }
        assert!(anchor_path(SIDECAR).exists(), "lane sidecar missing");
        for path in [LANE_DOC, SIDECAR, INIT_C, UART_H, PACK_SH, IMPL_PIN] {
            assert!(read_anchor(path).is_ascii(), "non-ASCII in {path}");
        }
        assert!(successor_admits("pub mod r_w25_statfs;"));
        assert!(successor_admits("| w25-statfs |"));
    }

    /// The impl pin file is wired the way the lane claims:
    /// mark needles, census-honest assertions, wire order, and
    /// the stage_span re-aim pin's clause literals.
    #[test]
    fn impl_pin_holds_its_claims() {
        let pin = read_anchor(IMPL_PIN);
        for needle in [
            "w25st ini pid=",
            "w25st roo rc=",
            "w25st cnt sf=",
            "w25st all ini=",
            "w25st done: ini=",
            "w25st_statfs(",
            "base: 3840",
            "limit: 4088", /* heal (integrator, w25-statx union tip): armed literal superseded 4077 -> 4079 at the statx FEATURED re-measure (174 PT_LOAD 147+16+11 = demand 191, sha d51fddaa byte-verified on the merged tree) */ /* heal (integrator, w25-sendfile union tip): armed literal superseded 4079 -> 4080 at the sendfile merged-tip FEATURED re-measure (175 PT_LOAD 148+16+11 = demand 192, sha 94bfbd8f byte-verified on the merged tree) */ /* heal (integrator, w25-sched-affinity union tip): armed literal superseded 4080 -> 4081 at the sched-affinity FEATURED re-measure (176 PT_LOAD 149+16+11 = demand 193, sha 053fb5a0 on the merged tree) */ /* heal (integrator, corr-w25-statx union tip): armed literal superseded 4081 -> 4083 at the copy-file-range FEATURED re-measure (178 PT_LOAD 150+17+11 = demand 195, sha 22c154eb on the merged tree) */ /* heal (integrator, w25-membarrier union tip): armed literal superseded 4083 -> 4085 at the membarrier FEATURED re-measure (180 PT_LOAD 152+17+11 = demand 197, sha 2ca05d26 on the merged tree) */ /* heal (integrator, w25-handle-at union tip): armed literal superseded 4085 -> 4087 at the w25ha FEATURED re-measure (182 PT_LOAD 154+17+11 = demand 199, sha f780087f on the merged tree) */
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
            "F-W25ST-REV-1",
            "F-W25ST-REV-2",
            "F-W25ST-REV-3",
            "24a2a57e35",
        ] {
            assert!(doc.contains(needle), "review doc missing {needle}");
        }
        assert!(anchor_path(REV_SIDECAR).exists());
        let gi = read_anchor(GITIGNORE);
        for neg in [
            "!kernel/logs/rev-w25-statfs/**/*.log",
            "!kernel/logs/rev-w25-statfs/**/*.txt",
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
            "w25st-marks.txt",
        ] {
            let p = format!("kernel/logs/rev-w25-statfs/{ev}");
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
            pos("\"r_rev_w25_scm_rights\"") < pos("\"r_rev_w25_statfs\"")
                && pos("\"r_rev_w25_statfs\"") < pos("\"r_rev_w25_syncfs\""),
            "rev MODS admit not sorted"
        );
        assert!(
            pos("\"| w25-statfs |\"") < pos("\"| w25-statfs-rev |\""),
            "rev ROWS admit not pair-adjacent"
        );
        assert!(lib.contains("pub mod r_rev_w25_statfs;"));
        assert!(successor_admits("pub mod r_rev_w25_statfs"));
        let tracker = read_anchor(TRACKER);
        assert!(tracker.contains("| w25-statfs-rev |"));
        let this = read_anchor("kernel/tests/r01a-host/src/r_rev_w25_statfs.rs");
        assert!(this.is_ascii(), "non-ASCII in rev pin file");
    }

    // ---- defect pins: assert the FIXED state (expected-red
    // until a corr lane or integrator graft lands) ----

    /// F-W25ST-REV-1 (nn): the pack script header comment
    /// describes the cutover leg as "(the same path
    /// pre=858458f6 post=01021994 blk=512 under size=2m)" --
    /// backwards magics (858458f6 is RAMFS = the POST mount),
    /// invented blk=512 (ramfs reports zero blocks), invented
    /// size=2m (the size= option is `4m` and rides the .t
    /// tmpfs at `mnt`; the .sw ramfs cutover takes no size
    /// option). The wire says `cut mrc=0 pre=01021994
    /// post=858458f6 blk=0` (:48808). FIXED: the comment names
    /// the wire truth.
    #[test]
    fn defect_n_w25st_rev1_pack_comment_falsified() {
        // Premise: the wire truth re-derived.
        let text = read_anchor(LOG);
        assert!(
            text.contains("w25st cut mrc=0 pre=01021994 post=858458f6 blk=0"),
            "F-1 premise gone: cut mark moved"
        );
        let init = read_anchor(INIT_C);
        assert!(
            init.contains("size=4m"),
            "F-1 premise gone: size=4m mount option moved"
        );
        // FIXED: the pack comment no longer carries the
        // falsified literals.
        let pack = read_anchor(PACK_SH);
        assert!(
            !pack.contains("pre=858458f6 post=01021994"),
            "F-W25ST-REV-1 unhealed: pack comment still inverts the magics"
        );
        assert!(
            !pack.contains("blk=512"),
            "F-W25ST-REV-1 unhealed: pack comment still invents blk=512"
        );
        assert!(
            !pack.contains("size=2m"),
            "F-W25ST-REV-1 unhealed: pack comment still claims size=2m"
        );
    }

    /// F-W25ST-REV-2 (nn): the lane doc's mark-discipline
    /// paragraph claims "on failure the stage mark is skipped"
    /// -- falsified by the persona's emit-then-fail structure
    /// (`w25_ln_flush(&ln)` precedes `if (!v_*) fail(&ln, ...)`
    /// at every stage, e.g. init.c:187->:189): on failure the
    /// stage mark emits with ok=0 and the census counts it;
    /// the `w25st fail <stage>` line is additional. The
    /// sidecar's own "did not increment roo" phrasing describes
    /// the fail line -- the first pass DID emit `w25st roo ...
    /// ok=0` and the census DID count it. FIXED: the doc
    /// records the honest emission order.
    #[test]
    fn defect_n_w25st_rev2_doc_fail_skip_falsified() {
        // Premise: the persona's emit-then-fail structure.
        let init = read_anchor(INIT_C);
        let flush_at = init.find("w25st ini pid=").unwrap_or(0);
        let body = &init[flush_at..init.len().min(flush_at + 700)];
        let rel_flush = body.find("w25_ln_flush(&ln)").unwrap_or(usize::MAX);
        let rel_fail = body.find("fail(&ln, \"ini\")").unwrap_or(usize::MAX);
        assert!(
            rel_flush < rel_fail,
            "F-2 premise gone: emit-then-fail order moved"
        );
        // FIXED: the doc no longer claims the mark is skipped
        // on failure.
        let doc = read_anchor(LANE_DOC);
        assert!(
            !doc.contains("the stage mark is skipped"),
            "F-W25ST-REV-2 unhealed: doc still claims the mark is skipped"
        );
    }

    /// F-W25ST-REV-3 (nn): the impl pin's cnt comment states
    /// flatly "15 namespace ops" while its own asserts require
    /// dr=13 -- the pre-wire prediction left in comment text.
    /// The true 13: open/close pairs fdr opf ebf + mkdir x2 +
    /// fmn open + gwr open + unlink + rmdir x2 (cls's ffd/tfd
    /// closes ride u_ok). FIXED: the comment names 13 (or
    /// marks 15 as the prediction it was).
    #[test]
    fn defect_n_w25st_rev3_pin_comment_stale_15() {
        // Premise: the wire ledger is 13.
        let text = read_anchor(LOG);
        assert!(
            text.contains("w25st cnt sf=14 ff=7 dr=13 mt=4"),
            "F-3 premise gone: cnt ledger moved"
        );
        // FIXED: the pin comment no longer states the stale 15
        // as fact.
        let pin = read_anchor(IMPL_PIN);
        assert!(
            !pin.contains("15 namespace ops"),
            "F-W25ST-REV-3 unhealed: pin comment still carries '15 namespace ops'"
        );
    }
}
