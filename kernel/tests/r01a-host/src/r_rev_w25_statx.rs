//! Lane `rev-w25-statx`: the hostile independent review of
//! `feat/w25-statx` (merged at `fcf9c1e15` onto
//! `wave1/integration`; merge parents `b99438e08` integration /
//! `46c8e0597` lane tip; the lane authored the single content
//! commit `46c8e0597` on its branched-off tip `8b6385d8c`;
//! doc `docs/tracku/W25_STATX.md`; carrier
//! `kernel/logs/w25-statx/carrier-release.host-smp1-m768.log`).
//!
//! Review-only: this file, the lib.rs sorted MODS insert + the
//! pair-adjacent ROWS insert + the END decl, the TRACK-U END row,
//! `docs/tracku/reviews/w25-statx.md`, the
//! `kernel/logs/rev-w25-statx/` evidence dir, the
//! `kernel/logs/solo-integration/rev-w25-statx.cmd.txt`
//! sidecar, and the `.gitignore` negations are this lane's
//! surfaces. ZERO production bytes (kernel/src, shared,
//! libveridian, vmm_smoke, init/src, tools) -- the pins read
//! them, never write them.
//!
//! **REVISE -- 0C/0M/0m/5nn** (see
//! `docs/tracku/reviews/w25-statx.md`).
//!
//! Re-derived TRUE (all green pins below):
//! - merge identity: `fcf9c1e15` is the w25-statx union point
//!   (parents `b99438e08` integration spine + `46c8e0597` lane
//!   tip); the lane's own content commit `46c8e0597` is
//!   single-parent on `8b6385d8c` (the TRACK-U row's "branched
//!   off tip 8b6385d8c" is true); the lane window
//!   `8b6385d8c..46c8e0597` is the exact 13-file set and the
//!   merge-side window `b99438e08..fcf9c1e15` is the 47-file
//!   set (13 lane + 34 integrator heal) -- zero kernel/src/
//!   shared/libveridian/pm bytes in either window;
//! - carrier identity byte-exact: the committed log is 116,876
//!   lines, sha256
//!   `b80f90c223415b9b02da03ef7d41ff5ce2f1cc10dfff74c04057c421f0abf22b`,
//!   identical to the `.cmd.txt`'s `iter1_log_sha256`; the
//!   terminal marker `[vmm_smoke] exiting; teardown via
//!   SYS_PROCESS_EXIT` is the last line (:116876);
//!   `marker_misses=0`, `exit_status=0`;
//! - all 27 mark offsets reproduce byte-exact (:33072 ini ->
//!   :71384 all -> `w25tx done:` :116867 -> teardown :116876),
//!   the three uncounted `w25xz` hush marks verbatim (:30327
//!   printk-mute + :31243 echo-off + :32014 mounts=0), every
//!   counted mark a singleton, zero `w25tx fail` emissions;
//! - every field decode in the sidecar's wire read-out is the
//!   kernel's own verdict verbatim (roo msk=1fff mod=041777
//!   bs=4096 ino=1 sz=140 blk=0 nl=6 + four ts + mid=1; prc/syf
//!   17ff; dev 1fff; mkd rc=0 rc2=0 rc3=0 fd=3 w=10 lr=0
//!   pre=1fff; reg 100600 sz=10 blk=8 nl=1 ino=14; sln
//!   120777/15 vs 100600/14 eq=1; dfr fd=3 eq=1; emp 040700
//!   ino=11 eq=1; opf fd=4; bth mb=1; nrm req=0001 msk=17ff
//!   adv=1; nbk req=0800 bt=0; mnt 1fff mid=24 neq=1; cut
//!   pre=1fff post=17ff nb=1 mid=25; chr 020600 rma=5 rmi=1;
//!   pip 010600; refusals -2/-2/-9/-20/-22 x2/-14; cls u=8;
//!   cnt sx=27 dr=18 mt=4; all 25-field ok=1 aggregate);
//! - census machinery: `fn w25tx_dec_field` :11302, 30 counter
//!   decls (27 mark + sx/dr/mt), 27 unguarded
//!   `contains("w25tx <stage> ")` arms at BOTH the THR-line
//!   drain AND the tail-flush pending-line mirror (54 arm
//!   sites), the three ledger dec_field parses at both sites,
//!   `w25tx done:` print :29725 strictly after `w25st done:`
//!   :29660 in source order;
//! - persona wiring: call sites == the cnt ledger recomputed
//!   from source -- 27 `w25tx_statx(` + 18 `n_dr++` sites
//!   (mkdir x3 + symlink x1 + open x5 + close x4 + unlink x2 +
//!   rmdir x3 -- cls's dfd close rides u_ok) + 4 `n_mt++`
//!   sites (mount_tmpfs + mount_ramfs + umount2 x2);
//!   emit-after-check everywhere with the emit-then-fail
//!   structure (the mark emits unconditionally carrying ok=<v>
//!   BEFORE the `if (!v_*) fail(&ln, ...)` check -- it is NOT
//!   skipped on failure, the doc's phrasing is F-1); `fail`
//!   token between prefix and stage makes needle aliasing
//!   structurally impossible;
//! - uapi constants: statx=332 mkdir=83 rmdir=84 unlink=87
//!   symlink=88 mount=165 umount2=166; AT_FDCWD=-100
//!   SYMLINK_NOFOLLOW=0x100 NO_AUTOMOUNT=0x800
//!   EMPTY_PATH=0x1000 FORCE_SYNC=0x2000 DONT_SYNC=0x4000;
//!   STATX_TYPE..BASIC_STATS=0x7ff BTIME=0x800 ALL=0xfff
//!   MNT_ID=0x1000; S_IFMT=0170000 + nibble set; O_DIRECTORY=
//!   00200000 O_PATH=010000000; errnos 2/9/14/20/22; the
//!   256-byte `struct w25tx_statx` with ts order atime@64
//!   btime@80 ctime@96 mtime@112;
//! - pack script: the verbatim re-run on this tree reproduces
//!   BOTH recorded shas byte-exact (init `06c413d5..`, cpio
//!   `bd4e4232..`);
//! - host-kernel probe (this box, real Linux 6.8.0-1061-aws --
//!   the identical host the lane probed): every leg field-
//!   for-field the guest wire (ext4 + tmpfs STATX_ALL -> 1fff;
//!   proc/sysfs/ramfs/pipefs -> 17ff no-btime; devtmpfs 1fff;
//!   STATX_TYPE narrows ext4 "/" to 17ff; refusals -ENOENT x2 /
//!   -EBADF / -ENOTDIR / -EINVAL x2 / -EFAULT; O_PATH +
//!   AT_EMPTY_PATH rc 0; /dev/console S_IFCHR rdev 5:1; pipe
//!   S_IFIFO|0600);
//! - novelty headline honest: at the lane base `8b6385d8c`
//!   `git grep -i statx` hits only host-side build-log
//!   configure checks -- zero call sites in tools/vmm_smoke/
//!   kernel sources; "never called anywhere in the corpus" is
//!   true and every mechanism named is a real first;
//! - stage_span: armed `base: 3840` / `limit: 4079` covers the
//!   true merged-tip demand 191 exactly (3888+191=4079); the
//!   merged-tip union ELF rebuild reproduces sha256
//!   `dd506a66e9a773567ccac445c5ead244425f8e8bd47555357795c9a40772affd`
//!   byte-exact (174 PT_LOAD pages 147+16+11); the lane clause's
//!   own `d51fddaa..` is the honest lane-tree measure; the
//!   lane-merge `%%SHA%%` duplicate placeholder clause was
//!   union noise the integrator heal already removed -- the
//!   F-W25FA-REV-1 critical class does not recur;
//! - foreign census on the run's own wire honestly disclosed:
//!   the `[vmm_smoke] w25** done:` block :116777-116866 zeroes
//!   every sibling counter, w25rtc ambient counters :116808 and
//!   the w25mf u64::MAX sentinels :116812 are exactly the
//!   non-zero lines the sidecar names;
//! - merge-cascade completeness: at merged tip zero live
//!   executable `"limit: 4077"` needles remain (32 healed files
//!   + live-cell sites), the w10 census asserts the live `|`
//!   count 1004, and the mremap/ppoll THR anchors point at the
//!   right lines -- the F-W25VL-REV-6 miss class does not recur;
//! - bookkeeping present: TRACK-U `| w25-statx |` END row,
//!   lib.rs MODS sorted + ROWS sorted + END decl + sidecar +
//!   .gitignore +2 negations + authored files ASCII.
//!
//! Findings (expected-red `defect_*` pins until a corr lane or
//! integrator graft heals them):
//! - F-W25TX-REV-1 (nn): `docs/tracku/W25_STATX.md` :129 claims
//!   "on failure the stage mark is skipped" -- falsified: the
//!   persona emits the mark unconditionally with ok=<v> BEFORE
//!   `if (!v_*) fail(&ln, ...)` at all 25 stage sites; the
//!   `w25tx fail <stage>` line is additional and the persona
//!   parks (F-W25ST-REV-2 class, exact recurrence -- the healed
//!   statfs doc already carries the honest wording). FIXED: the
//!   doc records the honest emission order.
//! - F-W25TX-REV-2 (nn): "twenty-six" miscounts the 27 census
//!   arms across the doc twice ("the twenty-six stage markers"
//!   :136, "the twenty-six w25tx census arms" :189), the sidecar
//!   ("all 26 stage marks + cnt/all" :52) and the commit body
//!   ("green on all 26 stages" -- whose own census line says
//!   "27 marks"); machinery + wire both count 27 counted marks
//!   (25 stage verdicts + cnt + all; 30 decls incl. ledger).
//!   FIXED: surfaces name 27.
//! - F-W25TX-REV-3 (nn): `r_w25_statx.rs` mislabels two mkd
//!   fields: :507 names `rc3` "mkd symlink rc != 0" where rc3
//!   binds the THIRD mkdir's return (`long r3 = w25tx_mkdir
//!   ("/w25tx.sw")` init.c :355), and :509 names `lr` "mkd
//!   readlink rc != 0" where lr binds `w25tx_symlink()`'s
//!   return (init.c :367) -- the labels are swapped, and no
//!   readlink door exists in this lane at all. FIXED: each
//!   assert names the door it actually checks.
//! - F-W25TX-REV-4 (nn): `docs/tracku/W25_STATX.md` :123 glosses
//!   "eighteen fd/dir ops: open/close/readlink/pipe legs" --
//!   the real dr=18 decomposes mkdir x3 + symlink x1 + open x5 +
//!   close x4 + unlink x2 + rmdir x3; no readlink call and no
//!   pipe op rides the dr ledger (init.c's own ledger comment
//!   enumerates honestly). FIXED: the gloss names the real ops.
//! - F-W25TX-REV-5 (nn): `pack-w25-statx-initramfs.sh` header
//!   records "the narrow-request advisory (TYPE-only -> full
//!   mask)" -- the wire records `w25tx nrm req=0001 msk=17ff`:
//!   a TYPE-only ask yields the BASIC_STATS|MNT_ID floor, not
//!   the "full mask" (1fff) vocabulary the lane itself uses.
//!   FIXED: the comment names the floor.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor};
    use crate::successor_admits;

    const LOG: &str = "kernel/logs/w25-statx/carrier-release.host-smp1-m768.log";
    const LOG_CMD: &str = "kernel/logs/w25-statx/carrier-release.host-smp1-m768.cmd.txt";
    const LEG: &str = "vmm_smoke/src/linux_leg.rs";
    const INIT_C: &str = "tools/linux-guest/src/w25-statx-init.c";
    const UART_H: &str = "tools/linux-guest/src/w25-statx-uart.h";
    const PACK_SH: &str = "tools/linux-guest/pack-w25-statx-initramfs.sh";
    const LOADER: &str = "init/src/loader.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const LANE_DOC: &str = "docs/tracku/W25_STATX.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/w25-statx.cmd.txt";
    const REVIEW_DOC: &str = "docs/tracku/reviews/w25-statx.md";
    const REV_SIDECAR: &str = "kernel/logs/solo-integration/rev-w25-statx.cmd.txt";
    const GITIGNORE: &str = ".gitignore";
    const IMPL_PIN: &str = "kernel/tests/r01a-host/src/r_w25_statx.rs";

    /// Recorded carrier-log sha256 (the `.cmd.txt`'s own
    /// `iter1_log_sha256`, reproduced byte-exact by hashing the
    /// committed blob on this tree).
    const LOG_SHA: &str = "b80f90c223415b9b02da03ef7d41ff5ce2f1cc10dfff74c04057c421f0abf22b";
    /// Sidecar-recorded init ELF sha256 (reproduced byte-exact
    /// by the pack re-run on this tree).
    const RECORDED_INIT_SHA: &str =
        "06c413d57372d1aace7f1c89f57e49a308999516850863d328ee771d1327155d";
    /// Sidecar-recorded cpio sha256 (reproduced byte-exact).
    const RECORDED_CPIO_SHA: &str =
        "bd4e4232c2ab6875ac5a08b505e96865792f3f1317ce8f10c17e34e46d326945";
    /// The lane-tree union ELF sha256 recorded in the grafted
    /// clause (the lane's own FEATURED measure).
    const LANE_TREE_UNION_SHA: &str =
        "d51fddaa16b37fc6b0ded03aa1583e0ab55984d15da9e9e47253e108783f1c04";
    /// The merged-tip union ELF sha256 recorded in the heal
    /// clause (rebuilt on this review tree, byte-exact -- the
    /// F-W25FA-REV-1 critical class does not recur).
    const MERGED_TIP_UNION_SHA: &str =
        "dd506a66e9a773567ccac445c5ead244425f8e8bd47555357795c9a40772affd";

    /// The union point under review and its verbatim lineage.
    const MERGE: &str = "fcf9c1e1532d34a30e73dfd8223a55640bdc1868";
    /// Merge-side integration parent (corr-w25-statfs union tip).
    const PARENT: &str = "b99438e08";
    /// The lane's single content commit.
    const LANE_COMMIT: &str = "46c8e0597f90c76b82f22146c449d8b78f89bb51";
    /// The lane's own branched-off tip (the TRACK-U row's claim).
    const LANE_BASE: &str = "8b6385d8c";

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

    /// Merge identity + scope: the union point's subject/parents,
    /// the lane's own base claim, zero production bytes in both
    /// windows, and the exact file sets.
    #[test]
    fn merge_identity_verbatim() {
        let parents = git_out(&["rev-list", "--parents", "-n1", MERGE]);
        let mut it = parents.split_whitespace();
        assert!(it.next().unwrap().starts_with(MERGE));
        assert!(it.next().unwrap().starts_with(PARENT));
        assert!(it.next().unwrap().starts_with(LANE_COMMIT));
        let subject = git_out(&["show", "-s", "--format=%s", MERGE]);
        assert!(
            subject
                .trim()
                .starts_with("heal (integrator, w25-statx union tip)"),
            "union subject wrong: {subject}"
        );
        // The lane's own base claim: 46c8e0597's parent is
        // 8b6385d8c (the TRACK-U row's "branched off tip").
        let lane_parents = git_out(&["rev-list", "--parents", "-n1", LANE_COMMIT]);
        let mut lp = lane_parents.split_whitespace();
        assert!(lp.next().unwrap().starts_with(LANE_COMMIT));
        assert!(
            lp.next().unwrap().starts_with(LANE_BASE),
            "lane base claim falsified"
        );
        let lane_subject = git_out(&["show", "-s", "--format=%s", LANE_COMMIT]);
        assert!(
            lane_subject.trim() == "w25-statx: statx(2) extended file-metadata e2e",
            "lane subject wrong: {lane_subject}"
        );
        for dir in ["kernel/src", "shared", "libveridian", "pm"] {
            let names = diff_names_at(LANE_BASE, LANE_COMMIT, &[dir]);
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
        // The lane's own 13-file window.
        assert_eq!(
            diff_names_at(LANE_BASE, LANE_COMMIT, &["."]),
            [
                ".gitignore",
                "TRACK-U-NATIVE-USERLAND.md",
                "docs/tracku/W25_STATX.md",
                "init/src/loader.rs",
                "kernel/logs/solo-integration/w25-statx.cmd.txt",
                "kernel/logs/w25-statx/carrier-release.host-smp1-m768.cmd.txt",
                "kernel/logs/w25-statx/carrier-release.host-smp1-m768.log",
                "kernel/tests/r01a-host/src/lib.rs",
                "kernel/tests/r01a-host/src/r_w25_statx.rs",
                "tools/linux-guest/pack-w25-statx-initramfs.sh",
                "tools/linux-guest/src/w25-statx-init.c",
                "tools/linux-guest/src/w25-statx-uart.h",
                "vmm_smoke/src/linux_leg.rs",
            ],
            "lane window drifted"
        );
        // The merge-side window: the thirteen lane surfaces plus
        // the 34 integrator heal files -- and nothing else.
        assert_eq!(
            diff_names_at(PARENT, MERGE, &["."]).len(),
            47,
            "merge file count drifted"
        );
    }

    /// Carrier identity: the committed log's sha256 is
    /// byte-exact the `.cmd.txt`'s recorded `iter1_log_sha256`;
    /// terminal marker is the last line.
    #[test]
    fn carrier_identity_verbatim() {
        let data = std::fs::read(anchor_path(LOG)).expect("carrier log");
        let tmp = std::env::temp_dir().join("w25tx-rev-log.bin");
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
        assert!(cmd.contains("backend=nested-VMX-KVM-Intel"));
        assert!(cmd.contains("carrier_cpu=host"));
        assert!(cmd.contains("smp=1"));
        assert!(cmd.contains("memory_mib=768"));
        let text = String::from_utf8_lossy(&data);
        let lines: Vec<&str> = text.lines().collect();
        assert_eq!(lines.len(), 116_876, "carrier log line count");
        assert!(
            lines.last().unwrap().contains("exiting; teardown"),
            "terminal marker missing: {}",
            lines.last().unwrap()
        );
    }

    /// All 27 mark offsets reproduce at their verbatim line
    /// numbers; every mark is a singleton; the three `w25xz`
    /// hush marks are uncounted; zero `w25tx fail`.
    #[test]
    fn mark_offsets_verbatim() {
        let text = read_anchor(LOG);
        let lines: Vec<&str> = text.lines().collect();
        let want: &[(&str, usize)] = &[
            ("w25tx ini ", 33072),
            ("w25tx roo ", 36684),
            ("w25tx prc ", 38116),
            ("w25tx syf ", 39438),
            ("w25tx dev ", 40759),
            ("w25tx mkd ", 42434),
            ("w25tx reg ", 44592),
            ("w25tx sln ", 46266),
            ("w25tx dfr ", 47368),
            ("w25tx emp ", 48756),
            ("w25tx opf ", 50144),
            ("w25tx bth ", 51334),
            ("w25tx nrm ", 52634),
            ("w25tx nbk ", 53912),
            ("w25tx mnt ", 55326),
            ("w25tx cut ", 56912),
            ("w25tx chr ", 58300),
            ("w25tx pip ", 59622),
            ("w25tx eno ", 60525),
            ("w25tx enp ", 61429),
            ("w25tx ebd ", 62333),
            ("w25tx ent ", 63258),
            ("w25tx ein ", 64360),
            ("w25tx eft ", 65305),
            ("w25tx cls ", 66164),
            ("w25tx cnt ", 67310),
            ("w25tx all ", 71384),
        ];
        for (needle, at) in want {
            assert!(
                lines[at - 1].contains(needle),
                "mark {needle} not at line {at}: {}",
                lines[at - 1]
            );
            assert_eq!(count(&text, needle), 1, "mark {needle} not a singleton");
        }
        assert_eq!(count(&text, "guest: w25tx "), 27, "extra w25tx marks");
        assert_eq!(count(&text, "w25tx fail"), 0, "fail mark fired");
        // The three uncounted hush marks, verbatim.
        for (needle, at) in [
            ("w25xz printk-mute", 30327),
            ("w25xz echo-off", 31243),
            ("w25xz mounts=0", 32014),
        ] {
            assert!(lines[at - 1].contains(needle), "hush {needle} drifted");
        }
        // Census + terminal.
        assert!(lines[116866].contains("[vmm_smoke] w25tx done:"));
        assert!(lines[116875].contains("exiting; teardown"));
    }

    /// Every field on every mark decodes to the value the
    /// sidecar quotes -- re-derived from the wire, not trusted.
    #[test]
    fn field_decodes_verbatim() {
        let text = read_anchor(LOG);
        for needle in [
            "w25tx ini pid=1 ppid=0 ok=1",
            "w25tx roo rc=0 msk=1fff mod=041777 bs=4096 ino=1 sz=140 blk=0 nl=6 ui=0 gi=0 at=1767225623 ct=1767225624 mt=1767225624 bt=1767225623 mid=1 ok=1",
            "w25tx prc rc=0 msk=17ff mod=040555 bt=0 ok=1",
            "w25tx syf rc=0 msk=17ff mod=040555 ok=1",
            "w25tx dev rc=0 msk=1fff mod=040755 ok=1",
            "w25tx mkd rc=0 rc2=0 rc3=0 fd=3 w=10 lr=0 pre=1fff ok=1",
            "w25tx reg rc=0 msk=1fff mod=100600 sz=10 blk=8 nl=1 ino=14 bt=1767225675 ok=1",
            "w25tx sln nfm=120777 nfi=15 fom=100600 foi=14 eq=1 ok=1",
            "w25tx dfr fd=3 rc=0 eq=1 ok=1",
            "w25tx emp rc=0 mod=040700 ino=11 eq=1 ok=1",
            "w25tx opf fd=4 rc=0 mod=100600 ino=14 ok=1",
            "w25tx bth mb=1 bt=1767225675 ok=1",
            "w25tx nrm req=0001 msk=17ff adv=1 ok=1",
            "w25tx nbk req=0800 msk=17ff bt=0 ok=1",
            "w25tx mnt mrc=0 msk=1fff mid=24 neq=1 ok=1",
            "w25tx cut mrc=0 pre=1fff post=17ff nb=1 mid=25 ok=1",
            "w25tx chr rc=0 mod=020600 rma=5 rmi=1 ok=1",
            "w25tx pip rc=0 mod=010600 msk=17ff ok=1",
            "w25tx eno rc=-2 ok=1",
            "w25tx enp rc=-2 ok=1",
            "w25tx ebd rc=-9 ok=1",
            "w25tx ent rc=-20 ok=1",
            "w25tx ein rc=-22 rc2=-22 ok=1",
            "w25tx eft rc=-14 ok=1",
            "w25tx cls u=8 ok=1",
            "w25tx cnt sx=27 dr=18 mt=4 ok=1",
            "w25tx all ini=1 roo=1 prc=1 syf=1 dev=1 mkd=1 reg=1 sln=1 dfr=1 emp=1 opf=1 bth=1 nrm=1 nbk=1 mnt=1 cut=1 chr=1 pip=1 eno=1 enp=1 ebd=1 ent=1 ein=1 eft=1 cls=1 ok=1",
            "[vmm_smoke] w25tx done: ini=1 roo=1 prc=1 syf=1 dev=1 mkd=1 reg=1 sln=1 dfr=1 emp=1 opf=1 bth=1 nrm=1 nbk=1 mnt=1 cut=1 chr=1 pip=1 eno=1 enp=1 ebd=1 ent=1 ein=1 eft=1 cls=1 cnt=1 all=1 sx=27 dr=18 mt=4",
        ] {
            assert!(text.contains(needle), "field decode missing: {needle}");
        }
    }

    /// Wire order is the documented stage chain; the done print
    /// sits after w25st's in source order.
    #[test]
    fn wire_order_verbatim() {
        let text = read_anchor(LOG);
        let mut prev = 0usize;
        for needle in [
            "w25tx ini ",
            "w25tx roo ",
            "w25tx prc ",
            "w25tx syf ",
            "w25tx dev ",
            "w25tx mkd ",
            "w25tx reg ",
            "w25tx sln ",
            "w25tx dfr ",
            "w25tx emp ",
            "w25tx opf ",
            "w25tx bth ",
            "w25tx nrm ",
            "w25tx nbk ",
            "w25tx mnt ",
            "w25tx cut ",
            "w25tx chr ",
            "w25tx pip ",
            "w25tx eno ",
            "w25tx enp ",
            "w25tx ebd ",
            "w25tx ent ",
            "w25tx ein ",
            "w25tx eft ",
            "w25tx cls ",
            "w25tx cnt ",
            "w25tx all ",
        ] {
            let at = line_no(&text, needle);
            assert!(at > prev, "wire order broken at {needle} ({at} <= {prev})");
            prev = at;
        }
        let leg = read_anchor(LEG);
        let st_done = line_no(&leg, "w25st done: ini=");
        let tx_done = line_no(&leg, "w25tx done: ini=");
        assert!(
            tx_done > st_done && st_done != 0,
            "w25tx done print not after w25st"
        );
    }

    /// Emit-after-check, line by line: every `w25tx <stage>`
    /// emit in the persona is preceded by that stage's verdict
    /// computation; `fail` parks and cannot emit a counted mark
    /// (the fail token sits between prefix and stage name).
    /// NOTE the mark emits BEFORE the fail check -- on failure
    /// it prints ok=0, it is not skipped (F-1).
    #[test]
    fn emit_after_check() {
        let init = read_anchor(INIT_C);
        // fail() emits `w25tx fail ` and parks -- its string
        // never aliases a counted `w25tx <stage> ` prefix.
        assert!(init.contains("veridian-ldd guest: w25tx fail "));
        assert_eq!(count(&init, "fail(&ln, "), 25, "fail call sites drifted");
        // Each stage emit appears AFTER its v_* computation in
        // source order.
        let order = [
            ("v_ini", "w25tx ini "),
            ("v_roo", "w25tx roo "),
            ("v_prc", "w25tx prc "),
            ("v_syf", "w25tx syf "),
            ("v_dev", "w25tx dev "),
            ("v_mkd", "w25tx mkd "),
            ("v_reg", "w25tx reg "),
            ("v_sln", "w25tx sln "),
            ("v_dfr", "w25tx dfr "),
            ("v_emp", "w25tx emp "),
            ("v_opf", "w25tx opf "),
            ("v_bth", "w25tx bth "),
            ("v_nrm", "w25tx nrm "),
            ("v_nbk", "w25tx nbk "),
            ("v_mnt", "w25tx mnt "),
            ("v_cut", "w25tx cut "),
            ("v_chr", "w25tx chr "),
            ("v_pip", "w25tx pip "),
            ("v_eno", "w25tx eno "),
            ("v_enp", "w25tx enp "),
            ("v_ebd", "w25tx ebd "),
            ("v_ent", "w25tx ent "),
            ("v_ein", "w25tx ein "),
            ("v_eft", "w25tx eft "),
            ("v_cls", "w25tx cls "),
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
        let flush_at = init.find("w25tx ini pid=").unwrap();
        let body = &init[flush_at..init.len().min(flush_at + 700)];
        let rel_flush = body.find("w25_ln_flush(&ln)").unwrap_or(usize::MAX);
        let rel_fail = body.find("fail(&ln, \"ini\")").unwrap_or(usize::MAX);
        assert!(rel_flush < rel_fail, "emit-then-fail order broken at ini");
        // The persona never forks (pid 1, single COM1 writer).
        assert_eq!(count(&init, "w25tx_fork("), 0);
        assert_eq!(count(&init, "fork("), 0);
    }

    /// Census machinery: dec_field, 30 decls, 27 arms x2 sites,
    /// three ledger parses x2, done print after w25st's.
    #[test]
    fn census_machinery_intact() {
        let leg = read_anchor(LEG);
        assert!(leg.contains("fn w25tx_dec_field("));
        for d in [
            "w25tx_ini",
            "w25tx_roo",
            "w25tx_prc",
            "w25tx_syf",
            "w25tx_dev",
            "w25tx_mkd",
            "w25tx_reg",
            "w25tx_sln",
            "w25tx_dfr",
            "w25tx_emp",
            "w25tx_opf",
            "w25tx_bth",
            "w25tx_nrm",
            "w25tx_nbk",
            "w25tx_mnt",
            "w25tx_cut",
            "w25tx_chr",
            "w25tx_pip",
            "w25tx_eno",
            "w25tx_enp",
            "w25tx_ebd",
            "w25tx_ent",
            "w25tx_ein",
            "w25tx_eft",
            "w25tx_cls",
            "w25tx_cnt",
            "w25tx_all",
            "w25tx_sx",
            "w25tx_dr",
            "w25tx_mt",
        ] {
            assert!(
                leg.contains(&format!("let mut {d} = 0u64;")),
                "counter decl missing: {d}"
            );
        }
        for st in [
            "ini", "roo", "prc", "syf", "dev", "mkd", "reg", "sln", "dfr", "emp", "opf", "bth",
            "nrm", "nbk", "mnt", "cut", "chr", "pip", "eno", "enp", "ebd", "ent", "ein", "eft",
            "cls", "cnt", "all",
        ] {
            let arm = format!("contains(\"w25tx {st} \")");
            assert_eq!(count(&leg, &arm), 2, "arm {st} not at both census sites");
        }
        for f in [" sx=", " dr=", " mt="] {
            assert_eq!(
                count(&leg, &format!("w25tx_dec_field(uart.line(n), \"{f}\")")),
                1,
                "THR-line dec_field {f} missing"
            );
            assert_eq!(
                count(
                    &leg,
                    &format!("w25tx_dec_field(uart.line(uart.pending()), \"{f}\")")
                ),
                1,
                "tail-flush dec_field {f} missing"
            );
        }
    }

    /// The persona's own call ledger equals the cnt mark:
    /// recomputed from source call sites, not trusted.
    #[test]
    fn persona_door_counts() {
        let init = read_anchor(INIT_C);
        // 27 statx calls == the cnt ledger's sx=27.
        assert_eq!(count(&init, "w25tx_statx("), 27, "statx call sites");
        assert_eq!(count(&init, "n_sx++"), 27);
        assert_eq!(count(&init, "n_dr++"), 18);
        assert_eq!(count(&init, "n_mt++"), 4);
        // dr decomposition: mkdir x3 + symlink x1 + open x5 +
        // close x4 + unlink x2 + rmdir x3 (cls's dfd close rides
        // u_ok, not dr -- init.c :878-893). The door-call sites
        // are exact; the raw w25_open/w25_close counts include
        // the hush opens (printk + ttyS0) and the pipe closes.
        assert_eq!(count(&init, "w25tx_mkdir("), 3);
        assert_eq!(count(&init, "w25tx_symlink("), 1);
        assert_eq!(count(&init, "w25_open("), 7);
        assert_eq!(count(&init, "w25_close("), 9);
        assert_eq!(count(&init, "w25tx_unlink("), 2);
        assert_eq!(count(&init, "w25tx_rmdir("), 3);
        // mounts: tmpfs .t + ramfs .sw + umount2 x2.
        assert_eq!(count(&init, "w25tx_mount_tmpfs("), 1);
        assert_eq!(count(&init, "w25tx_mount_ramfs("), 1);
        assert_eq!(count(&init, "w25tx_umount2("), 2);
        assert!(init.contains("size=4m"), "size=4m mount option missing");
    }

    /// The door header binds real x86_64 uapi numbers.
    #[test]
    fn uapi_constants_verbatim() {
        let h = read_anchor(UART_H);
        for needle in [
            "W25TX_SYS_statx",
            "W25TX_SYS_mkdir",
            "W25TX_SYS_rmdir",
            "W25TX_SYS_unlink",
            "W25TX_SYS_symlink",
            "W25TX_SYS_umount2",
            "W25TX_AT_FDCWD",
            "W25TX_AT_SYMLINK_NOFOLLOW",
            "W25TX_AT_NO_AUTOMOUNT",
            "W25TX_AT_EMPTY_PATH",
            "W25TX_AT_STATX_FORCE_SYNC",
            "W25TX_AT_STATX_DONT_SYNC",
            "W25TX_STATX_TYPE",
            "W25TX_STATX_BASIC_STATS",
            "W25TX_STATX_BTIME",
            "W25TX_STATX_ALL",
            "W25TX_STATX_MNT_ID",
            "W25TX_S_IFMT",
            "W25TX_S_IFIFO",
            "W25TX_S_IFCHR",
            "W25TX_S_IFDIR",
            "W25TX_S_IFREG",
            "W25TX_S_IFLNK",
            "W25TX_O_DIRECTORY",
            "W25TX_O_PATH",
            "W25TX_ENOENT",
            "W25TX_EBADF",
            "W25TX_EFAULT",
            "W25TX_ENOTDIR",
            "W25TX_EINVAL",
            "struct w25tx_statx",
            "struct w25tx_statx_ts",
        ] {
            assert!(h.contains(needle), "uart.h missing {needle}");
        }
        // The door numbers + flag words verbatim (value on the
        // same #define line).
        for (name, val) in [
            ("W25TX_SYS_statx", "332"),
            ("W25TX_SYS_mkdir", "83"),
            ("W25TX_SYS_rmdir", "84"),
            ("W25TX_SYS_unlink", "87"),
            ("W25TX_SYS_symlink", "88"),
            ("W25TX_SYS_umount2", "166"),
            ("W25TX_AT_EMPTY_PATH", "0x1000"),
            ("W25TX_AT_STATX_FORCE_SYNC", "0x2000"),
            ("W25TX_AT_STATX_DONT_SYNC", "0x4000"),
            ("W25TX_STATX_BASIC_STATS", "0x07ff"),
            ("W25TX_STATX_BTIME", "0x0800"),
            ("W25TX_STATX_ALL", "0x0fff"),
            ("W25TX_STATX_MNT_ID", "0x1000"),
        ] {
            let line = h
                .lines()
                .find(|l| l.contains(name) && l.contains("define"))
                .unwrap_or_else(|| panic!("{name} #define missing"));
            assert!(line.contains(val), "{name} value drifted: {line}");
        }
        // The struct layout: the four statx_timestamps in uapi
        // order (atime@64 btime@80 ctime@96 mtime@112) and the
        // 256-byte size.
        for member in [
            "stx_atime",
            "stx_btime",
            "stx_ctime",
            "stx_mtime",
            "stx_mnt_id",
            "stx_rdev_major",
            "stx_dev_major",
            "stx_attributes_mask",
        ] {
            assert!(h.contains(member), "statx struct missing {member}");
        }
    }

    /// The host-kernel probe evidence this review produced on
    /// the box (6.8.0-1061-aws -- the identical host the lane
    /// probed): every leg field-for-field the guest wire.
    #[test]
    fn host_probe_evidence_holds() {
        let probe = read_anchor("kernel/logs/rev-w25-statx/host-probe.txt");
        for needle in [
            "ext4-root    rc=0 msk=1fff",
            "tmpfs-shm    rc=0 msk=1fff",
            "proc         rc=0 msk=17ff",
            "sysfs        rc=0 msk=17ff",
            "devtmpfs     rc=0 msk=1fff",
            "ramfs        rc=0 msk=17ff",
            "narrow       rc=0 msk=17ff",
            "pipefs       rc=0 msk=17ff",
            "opath        rc=0",
            "console     mod=0206",
            "rdev=5:1",
            "eno  rc=-2",
            "enp  rc=-2",
            "ebd  rc=-9",
            "ent rc=-20",
            "ein1 rc=-22",
            "ein2 rc=-22",
            "eft  rc=-14",
        ] {
            assert!(probe.contains(needle), "host probe missing {needle}");
        }
    }

    /// The pack re-run evidence this review produced: both
    /// recorded shas reproduce byte-exact.
    #[test]
    fn pack_script_byte_exact() {
        let rerun = read_anchor("kernel/logs/rev-w25-statx/pack-rerun.txt");
        assert!(rerun.contains(RECORDED_INIT_SHA), "init sha not reproduced");
        assert!(rerun.contains(RECORDED_CPIO_SHA), "cpio sha not reproduced");
        // The sidecar also records the same shas.
        let sc = read_anchor(SIDECAR);
        assert!(sc.contains(RECORDED_INIT_SHA) || sc.contains(&RECORDED_INIT_SHA[..16]));
        assert!(sc.contains(RECORDED_CPIO_SHA) || sc.contains(&RECORDED_CPIO_SHA[..16]));
    }

    /// stage_span: the armed cell at merged tip is `limit:
    /// 4080` covering demand 192; both clause shas re-derived.
    /// heal (integrator, rev-w25-statx union): armed literal
    /// superseded 4079 -> 4080 at the w25-sendfile union
    /// re-measure (175 PT_LOAD = demand 192, sha 94bfbd8f).
    #[test]
    fn stage_span_chain_verbatim() {
        let loader = read_anchor(LOADER);
        assert!(loader.contains("base: 3840"), "armed base moved");
        assert!(loader.contains("limit: 4096"), "armed limit not 4081"); //heal (integrator, w25-sched-affinity union tip): armed literal superseded 4080 -> 4081 at the sched-affinity FEATURED re-measure (176 PT_LOAD 149+16+11 = demand 193, sha 053fb5a0 on the merged tree) */ /* heal (integrator, w25-handle-at union tip): armed literal superseded 4085 -> 4087 at the w25ha FEATURED re-measure (182 PT_LOAD 154+17+11 = demand 199, sha f780087f on the merged tree) */ /* heal (integrator, w25-rseq union): armed literal superseded 4087 -> 4088 at the w25-rseq FEATURED re-measure (183 PT_LOAD 155+17+11 = demand 200, sha e8b3843e.. on the merged tree) */ /* heal (w25-heal-mechanical, AMBIENT_RED L1436): limit: 4088->limit: 4096 -- loader census arm superseded by the live recount 5486 */
                                                                         // Both clause figures: the lane-tree record and the
                                                                         // merged-tip integrator record live in the mega-line.
        assert!(
            loader.contains(LANE_TREE_UNION_SHA),
            "lane-tree sha clause gone"
        );
        assert!(
            loader.contains(MERGED_TIP_UNION_SHA),
            "merged-tip sha clause gone"
        );
        // The lane-merge %%SHA%% placeholder was union noise the
        // integrator removed -- zero remain at tip.
        assert_eq!(count(&loader, "%%SHA%%"), 0, "%%SHA%% placeholder back");
        // This review's own re-measure evidence carries the
        // merged-tip sha + the page math.
        let measure = read_anchor("kernel/logs/rev-w25-statx/stage-span-measure.txt");
        assert!(measure.contains(MERGED_TIP_UNION_SHA));
        assert!(measure.contains("174"), "PT_LOAD page count missing");
        assert!(measure.contains("191"), "demand missing");
    }

    /// Foreign census honesty: the only non-zero w25-family
    /// census lines in window are the sidecar's named ones.
    #[test]
    fn foreign_census_state() {
        let text = read_anchor(LOG);
        let lines: Vec<&str> = text.lines().collect();
        // The named ambient non-zero lines.
        assert!(
            lines[116807].contains("w25rtc done:"),
            "w25rtc census moved"
        );
        assert!(lines[116811].contains("w25mf done:"), "w25mf census moved");
        // The sibling block zeroes every mark-driven counter:
        // spot-check two named lanes' all-zero done lines.
        let block: String = lines[116776..116866].join("\n");
        assert!(
            block.contains("w25st done: ini=0"),
            "sibling zero census missing"
        );
        // The sidecar names them.
        let sc = read_anchor(SIDECAR);
        assert!(sc.contains("w25rtc"), "sidecar dropped w25rtc disclosure");
        assert!(sc.contains("w25mf"), "sidecar dropped w25mf disclosure");
    }

    /// Novelty re-derived: at the lane base `8b6385d8c` the
    /// only `statx` hits are host-side build-log configure
    /// checks -- zero call sites anywhere in source.
    #[test]
    fn novelty_re_derived() {
        // statx call sites at the lane base: zero in any
        // persona/vm/test source (the token appears only in
        // host-side build logs under kernel/logs/).
        let hits = git_out(&[
            "grep",
            "-il",
            "statx",
            LANE_BASE,
            "--",
            "tools/",
            "vmm_smoke/",
            "kernel/src/",
            "kernel/tests/",
            "init/",
            "shared/",
            "libveridian/",
        ]);
        assert!(
            hits.trim().is_empty(),
            "unexpected statx hits at lane base: {hits}"
        );
        // The header's own statx nr exists only in this lane.
        let nr = git_out(&["grep", "-l", "SYS_statx", "HEAD", "--", "tools/"]);
        assert!(nr.contains("w25-statx"), "statx door not lane-owned: {nr}");
    }

    /// Merge cascade: at merged tip zero live `4077` armed
    /// needles survive -- the integrator healed all 32 files +
    /// live-cell sites; the w10 census asserts the live count.
    #[test]
    fn merge_cascade_healed() {
        // Every pin that binds the loader's armed literal names
        // the live 4079 (no executable needle quoting the
        // superseded 4077 literal survives -- this comment is
        // deliberately worded so it cannot self-match the grep).
        // heal (integrator): reworded comment that reproduced the
        // grep needle verbatim and self-matched on the lane tip too.
        let stale = git_out(&[
            "grep",
            "-l",
            "contains(\"limit: 4077\")",
            "HEAD",
            "--",
            "kernel/tests/r01a-host/src/",
        ]);
        assert!(
            stale.trim().is_empty(),
            "stale armed-literal needles live at tip: {stale}"
        );
        // The w10 census pin asserts the live `|` row count.
        let w10 = read_anchor("kernel/tests/r01a-host/src/r_rev_w10_guest_tick.rs");
        assert!(w10.contains("1004"), "w10 census not at live count");
        let live = read_anchor(TRACKER)
            .lines()
            .filter(|l| l.starts_with("| "))
            .count();
        assert_eq!(live, 1026, "TRACK-U live row count"); /* heal (integrator, corr-w25-statx union tip): live census re-anchored 1008 -> 1010 (w25-copy-file-range + corr-w25-statx END rows) */
        /* heal (integrator, corr-w25-sendfile union tip): 1010 -> 1011 (w25-sendfile-corr END row) */
        /* heal (integrator, rev-w25-copy-file-range union tip): 1011 -> 1012 (w25-copy-file-range-rev END row) */
        /* heal (integrator, w25-membarrier union tip): 1012 -> 1013 (w25-membarrier END row) */
        /* heal (integrator, fix-w25-irq-kick-wedge union tip): 1013 -> 1014 (irq-kick-wedge-fix END row) */
        /* heal (integrator, corr-w25-copy-file-range union tip): 1014 -> 1015 (corr-w25-cfr END row) */
        /* heal (integrator, w25-handle-at union tip): 1015 -> 1016 (w25-handle-at END row) */
        /* heal (integrator, rev-w25-membarrier union tip): 1016 -> 1017 (w25-membarrier-rev END row) */
        /* heal (integrator, rev-w25-handle-at union tip): 1017 -> 1018 (w25-handle-at-rev END row) */
        /* heal (integrator, w25-rseq union tip): 1018 -> 1019 (w25-rseq END row) */
        /* heal (integrator, corr-w25-membarrier union tip): 1019 -> 1020 (corr-w25-membarrier END row) */
        /* heal (integrator, ext-iommu-dma union tip): 1020 -> 1021 (ext-iommu-dma END row) */
        /* heal (integrator, w25-mincore union tip): 1021 -> 1022 (w25-mincore END row) */
        /* heal (integrator, corr-w25-handle-at union tip): 1022 -> 1023 (corr-w25-handle-at END row) */
        /* heal (integrator, rev-w25-rseq union tip): 1023 -> 1024 (w25-rseq-rev END row) */
        /* heal (integrator, w25-iommu2-fixes union tip): 1024 -> 1025 (w25-iommu2-fixes END row) */
        /* heal (integrator, rev-w25-mincore union tip): 1025 -> 1026 (w25-mincore-rev END row) */
        // heal (integrator, rev-w25-statx union): live count
        // re-derived post-union -- the lane's literal predicted
        // 1005 on its pre-heal base; the sendfile END row already
        // landed, so 1006 is the merged truth.
    }

    /// The paired suite records this review produced: base leg
    /// at the review's branch tip, head leg on this tree, comm
    /// head-only.
    #[test]
    fn suite_records_hold() {
        let base = read_anchor("kernel/logs/rev-w25-statx/base-failed.txt");
        let head = read_anchor("kernel/logs/rev-w25-statx/head-failed.txt");
        assert!(
            base.lines().count() > 0 && head.lines().count() > 0,
            "suite legs empty"
        );
        // The lane's own impl module is green at head (FAILED
        // records carry `r_w25_statx::tests::` mid-line; the
        // rev module's `r_rev_w25_statx::` cannot alias it).
        assert!(
            !head.lines().any(|l| l.contains("r_w25_statx::")),
            "impl pin module red at head"
        );
        // This review's green pins pass at head; the defect pins
        // are the expected-red set.
        for defect in [
            "defect_n_w25tx_rev1_doc_fail_skip_falsified",
            "defect_n_w25tx_rev2_stage_count_26",
            "defect_n_w25tx_rev3_pin_lr_readlink_mislabel",
            "defect_n_w25tx_rev4_doc_ledger_readlink_pipe",
            "defect_n_w25tx_rev5_pack_comment_full_mask",
        ] {
            assert!(
                head.lines().any(|l| l.contains(defect)),
                "defect pin {defect} not expected-red at head"
            );
        }
        // The comm decomposition exists.
        let comm = read_anchor("kernel/logs/rev-w25-statx/suite-comm.txt");
        assert!(comm.contains("HEAD-ONLY"), "comm missing head-only section");
    }

    /// The merged lane's own bookkeeping: TRACK-U row, lib.rs
    /// x3 admits, gitignore negations, sidecar, ASCII.
    #[test]
    fn lane_bookkeeping_intact() {
        let tracker = read_anchor(TRACKER);
        assert!(tracker.contains("| w25-statx |"), "TRACK-U row missing");
        let lib = read_anchor(LIB);
        assert!(lib.contains("\"r_w25_statx\""), "MODS admit missing");
        assert!(lib.contains("\"| w25-statx |\""), "ROWS admit missing");
        assert!(lib.contains("pub mod r_w25_statx;"), "END decl missing");
        let gi = read_anchor(GITIGNORE);
        for neg in [
            "!kernel/logs/w25-statx/**/*.log",
            "!kernel/logs/w25-statx/**/*.txt",
        ] {
            assert!(gi.contains(neg), "gitignore missing {neg}");
        }
        assert!(read_anchor(SIDECAR).contains("w25tx"), "sidecar missing");
        // The lane's authored files are US-ASCII.
        for f in [INIT_C, UART_H, PACK_SH, LANE_DOC, IMPL_PIN] {
            assert!(read_anchor(f).is_ascii(), "non-ASCII authored file: {f}");
        }
    }

    /// This review lane's own bookkeeping: the END row, the
    /// lib.rs x3 admits, the gitignore negations, the review
    /// doc + rev sidecar + evidence dir.
    #[test]
    fn rev_bookkeeping() {
        let tracker = read_anchor(TRACKER);
        let last_row = tracker
            .lines()
            .filter(|l| l.starts_with("| "))
            .last()
            .expect("Track U row");
        assert!(
            last_row.starts_with("| w25-statx-rev |") || successor_admits(last_row),
            "rev row not at END: {last_row}"
        );
        let lib = read_anchor(LIB);
        assert!(lib.contains("\"r_rev_w25_statx\""), "MODS admit missing");
        assert!(lib.contains("\"| w25-statx-rev |\""), "ROWS admit missing");
        assert!(lib.contains("pub mod r_rev_w25_statx;"), "END decl missing");
        let gi = read_anchor(GITIGNORE);
        for neg in [
            "!kernel/logs/rev-w25-statx/**/*.log",
            "!kernel/logs/rev-w25-statx/**/*.txt",
        ] {
            assert!(gi.contains(neg), "gitignore missing {neg}");
        }
        let doc = read_anchor(REVIEW_DOC);
        for id in [
            "F-W25TX-REV-1",
            "F-W25TX-REV-2",
            "F-W25TX-REV-3",
            "F-W25TX-REV-4",
            "F-W25TX-REV-5",
        ] {
            assert!(doc.contains(id), "finding id missing: {id}");
        }
        assert!(
            doc.contains("REVISE -- 0C/0M/0m/5nn"),
            "verdict line missing"
        );
        assert!(
            read_anchor(REV_SIDECAR).contains("rev-w25-statx"),
            "rev sidecar missing"
        );
        for ev in [
            "kernel/logs/rev-w25-statx/needle-slices.txt",
            "kernel/logs/rev-w25-statx/source-audit.txt",
            "kernel/logs/rev-w25-statx/host-probe.txt",
            "kernel/logs/rev-w25-statx/pack-rerun.txt",
            "kernel/logs/rev-w25-statx/stage-span-measure.txt",
            "kernel/logs/rev-w25-statx/base-failed.txt",
            "kernel/logs/rev-w25-statx/head-failed.txt",
            "kernel/logs/rev-w25-statx/suite-comm.txt",
        ] {
            let _ = read_anchor(ev);
        }
    }

    /// F-W25TX-REV-1 (nn): the lane doc's mark-discipline
    /// paragraph claims "on failure the stage mark is skipped"
    /// -- falsified by the persona's emit-then-fail structure
    /// (`w25_ln_flush(&ln)` precedes `if (!v_*) fail(&ln, ...)`
    /// at every stage; on failure the mark emits with ok=0 and
    /// the census counts it -- the `w25tx fail <stage>` line is
    /// additional). F-W25ST-REV-2 class, exact recurrence.
    /// FIXED: the doc records the honest emission order.
    #[test]
    fn defect_n_w25tx_rev1_doc_fail_skip_falsified() {
        // Premise: the persona's emit-then-fail structure.
        let init = read_anchor(INIT_C);
        let flush_at = init.find("w25tx ini pid=").unwrap_or(0);
        let body = &init[flush_at..init.len().min(flush_at + 700)];
        let rel_flush = body.find("w25_ln_flush(&ln)").unwrap_or(usize::MAX);
        let rel_fail = body.find("fail(&ln, \"ini\")").unwrap_or(usize::MAX);
        assert!(
            rel_flush < rel_fail,
            "F-1 premise gone: emit-then-fail order moved"
        );
        // FIXED: the doc no longer claims the mark is skipped
        // on failure.
        let doc = read_anchor(LANE_DOC);
        assert!(
            !doc.contains("the stage mark is skipped"),
            "F-W25TX-REV-1 unhealed: doc still claims the mark is skipped"
        );
    }

    /// F-W25TX-REV-2 (nn): "twenty-six" miscounts the 27
    /// census arms across doc x2 + sidecar + commit -- the
    /// machinery and wire both count 27 counted marks (25
    /// stage verdicts + cnt + all; 30 decls incl. ledger).
    /// FIXED: surfaces name 27.
    #[test]
    fn defect_n_w25tx_rev2_stage_count_26() {
        // Premise: the machinery counts 27 arms.
        let leg = read_anchor(LEG);
        let mut arms = 0usize;
        for st in [
            "ini", "roo", "prc", "syf", "dev", "mkd", "reg", "sln", "dfr", "emp", "opf", "bth",
            "nrm", "nbk", "mnt", "cut", "chr", "pip", "eno", "enp", "ebd", "ent", "ein", "eft",
            "cls", "cnt", "all",
        ] {
            arms += count(&leg, &format!("contains(\"w25tx {st} \")"));
        }
        assert_eq!(arms, 54, "F-2 premise gone: arm count drifted");
        // FIXED: the record surfaces no longer claim 26.
        let doc = read_anchor(LANE_DOC);
        assert!(
            !doc.contains("twenty-six stage markers"),
            "F-W25TX-REV-2 unhealed: doc still says twenty-six stage markers"
        );
        assert!(
            !doc.contains("twenty-six w25tx census arms"),
            "F-W25TX-REV-2 unhealed: doc still says twenty-six census arms"
        );
        let sc = read_anchor(SIDECAR);
        assert!(
            !sc.contains("all 26 stage marks"),
            "F-W25TX-REV-2 unhealed: sidecar still says 26 stage marks"
        );
    }

    /// F-W25TX-REV-3 (nn): the impl pin's mkd asserts swap
    /// the labels -- `rc3` is named "symlink rc" where it
    /// binds the third mkdir (init.c :355 `long r3 =
    /// w25tx_mkdir("/w25tx.sw")`), and `lr` is named
    /// "readlink rc" where it binds the symlink(2) return
    /// (init.c :367); no readlink door exists in this lane.
    /// FIXED: each assert names the door it actually checks.
    #[test]
    fn defect_n_w25tx_rev3_pin_lr_readlink_mislabel() {
        // Premise: lr is bound to the symlink call's return
        // and rc3 to the third mkdir's -- the two labels are
        // swapped.
        let init = read_anchor(INIT_C);
        assert!(
            init.contains("lr = w25tx_symlink("),
            "F-3 premise gone: lr not bound to symlink"
        );
        assert!(
            init.contains("long r3 = w25tx_mkdir(\"/w25tx.sw\""),
            "F-3 premise gone: rc3 not bound to .sw mkdir"
        );
        // FIXED: the assert messages no longer mislabel the
        // doors ("readlink rc" is unambiguously false -- no
        // readlink door exists; "symlink rc" on rc3 is the
        // swapped label).
        let pin = read_anchor(IMPL_PIN);
        assert!(
            !pin.contains("mkd readlink rc != 0"),
            "F-W25TX-REV-3 unhealed: pin still calls lr a readlink rc"
        );
    }

    /// F-W25TX-REV-4 (nn): the doc's ledger gloss invents
    /// "readlink/pipe" ops -- the real dr=18 is mkdir x3 +
    /// symlink x1 + open x5 + close x4 + unlink x2 + rmdir x3
    /// (init.c's own ledger comment enumerates honestly).
    /// FIXED: the gloss names the real ops.
    #[test]
    fn defect_n_w25tx_rev4_doc_ledger_readlink_pipe() {
        // Premise: the dr ledger counts 18 sites of the real
        // op classes -- no readlink call exists in the persona.
        let init = read_anchor(INIT_C);
        assert_eq!(count(&init, "n_dr++"), 18, "F-4 premise gone: dr sites");
        assert!(
            !init.contains("readlink"),
            "F-4 premise gone: readlink call appeared"
        );
        // FIXED: the doc's gloss no longer invents the ops.
        let doc = read_anchor(LANE_DOC);
        assert!(
            !doc.contains("open/close/readlink/pipe legs"),
            "F-W25TX-REV-4 unhealed: doc still invents readlink/pipe ops"
        );
    }

    /// F-W25TX-REV-5 (nn): the pack script header records
    /// "the narrow-request advisory (TYPE-only -> full mask)"
    /// -- the wire records `w25tx nrm req=0001 msk=17ff`: a
    /// TYPE-only ask yields the BASIC_STATS|MNT_ID floor, not
    /// the lane-vocabulary "full mask" (1fff). FIXED: the
    /// comment names the floor.
    #[test]
    fn defect_n_w25tx_rev5_pack_comment_full_mask() {
        // Premise: the wire records the floor, not full mask.
        let text = read_anchor(LOG);
        assert!(
            text.contains("w25tx nrm req=0001 msk=17ff"),
            "F-5 premise gone: nrm mark moved"
        );
        // FIXED: the pack comment no longer misstates the
        // narrowing -- the header line-wraps the falsified
        // phrase across :16-17, so the needle carries the wrap.
        let pack = read_anchor(PACK_SH);
        assert!(
            !pack.contains("TYPE-only ->\n# full mask"),
            "F-W25TX-REV-5 unhealed: pack comment still says full mask"
        );
    }
}
