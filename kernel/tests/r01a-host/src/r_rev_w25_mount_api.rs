//! Lane `rev-w25-mount-api`: the hostile independent review
//! pins for `feat/w25-mount-api` merged at `b5f338c20` (the
//! wave1/integration tip; parents `d588a472d` the integration
//! side and `c16e73f60` the lane tip; the lane back-merged
//! integration at `d68593b40` and re-derived stage_span at its
//! own tip). The review re-derived every claim from committed
//! bytes -- verdict **REVISE -- 0C/0M/0m/5nn** (see
//! `docs/tracku/reviews/w25-mount-api.md`).
//!
//! Re-derived TRUE (all green pins below):
//! - carrier identity: 113,095 lines, sha256 539e373b...461d0,
//!   teardown tail :113095, marker=observed, misses=0, exit 0,
//!   zero real fault lines (the three BUG substring hits are
//!   `[TIMER DEBUG]` :207/:209/:211);
//! - all fifteen `w25ma` marks byte-exact at their own line
//!   numbers in wire order :46535..:68547 -> census :113088 ->
//!   teardown :113095; singletons; zero fail marks, zero `w25ma
//!   bnd` marks (the honest refusal door never fired);
//! - field-exact decodes: fs_context fd 3, -ENODEV on the
//!   bogus fsopen, the wrong-stage pair both -EBUSY on the
//!   wire (the tolerated bound is -EBUSY/-EINVAL each),
//!   detached-mount fd 4, TMPFS_MAGIC 01021994 + f_blocks=1024
//!   (the size=4m config verbatim), open_tree fd 5 with the
//!   fallback unfired fb=-1, clone-attach rc 0 + witness stat
//!   ino=6 sz=10984 (the persona's own binary verbatim),
//!   umounts rc 0 + post-umount -ENOENT + cl=0 close-sum;
//! - census machinery: 16 decls + 16 unguarded arms x2 sites +
//!   mounts/umounts/files ledgers fed by `w25nl_dec_field` at
//!   both sites + `w25ma done:` strictly after w25nl's (and
//!   w25pv's, w25kc's) print -- chronological;
//! - stage_span chain verified at every hop: the lane clause's
//!   154/171/4059 sha 7a879fdb is the lane-tip measure and the
//!   union clause's 156/173/4061 sha 559838ce is the merged-tip
//!   measure -- this review rebuilt the merged-tip ELF with the
//!   verbatim agent.ld RUSTFLAGS recipe and reproduced
//!   559838ced9.. byte-exact;
//! - merge scope = the declared 13 files, zero
//!   kernel/src/shared/libveridian/pm bytes;
//! - persona rebuild byte-exact (init sha eac1fb5d.. 10,984 B,
//!   cpio sha c9d16dc7.. 12,288 B);
//! - novelty: zero w25ma/fsopen/fsconfig/fsmount/move_mount/
//!   open_tree persona marks on the parent tree (fsopen's only
//!   parent hits are `CC fs/fsopen.o` kernel build lines -- the
//!   kernel-side implementation this lane exercises);
//! - early-wire hush class + foreign staged feed inert, both
//!   disclosed honestly.
//!
//! Five `defect_*` pins assert the FIXED states and stay
//! expected-red until the corrective lane lands -- all nn
//! (record-surface falsity), no evidence defect:
//! - `defect_n_w25ma_rev1_tracku_stagespan_measure`: the
//!   TRACK-U `| w25-mount-api |` row records the LANE-tip
//!   measure (154 PT_LOAD = 128+15+11, demand 171, band
//!   3888..4059, sha 7a879fdb) under the words "re-measure on
//!   this merged tip" -- the merged-tip truth is the union
//!   clause's 156/173/4061 sha 559838ce (rebuilt byte-exact).
//!   FIXED: the row records the merged-tip measure.
//! - `defect_n_w25ma_rev2_move_mount_mask_stale`: the header
//!   declares `W25MA_MOVE_MOUNT__MASK 0x00000177` under a
//!   "re-checked vs linux/mount.h" claim repeated by the
//!   sidecar -- the staged kernel's uapi carries 0x00000377
//!   (MOVE_MOUNT_SET_GROUP 0x100 + MOVE_MOUNT_BENEATH 0x200,
//!   since 6.8; staged kernel 7.1.13). Dead constant, zero
//!   wire impact; falsified re-check provenance. FIXED: the
//!   declared value is 0x00000377.
//! - `defect_n_w25ma_rev3_statfs_fsid_wide`: `w25ma_statfs`
//!   declares `long long f_fsid[2]` (16 B) vs uapi
//!   `__kernel_fsid_t` = `int val[2]` (8 B) -- every later
//!   field offset (f_namelen/f_frsize/f_flags/f_spare) sits
//!   8 B high vs the "x86_64 struct statfs" the header claims;
//!   sizeof becomes 128 vs the real 120. All consumed fields
//!   (f_type@0, f_bsize@8, f_blocks@16) precede f_fsid, so the
//!   wire bytes are right; the declared layout is wrong for
//!   any future read. FIXED: the fsid member is 8 bytes.
//! - `defect_n_w25ma_rev4_sidecar_clk_gloss`: the sidecar
//!   glosses `clk=0` as "guest monotonic clock epoch" and
//!   "clock_gettime(CLOCK_MONOTONIC) reads 0 ms" -- the field
//!   prints `crc`, the clock_gettime syscall's RETURN CODE
//!   (0 = success), never a clock reading (init.c :152 "a
//!   CLOCK_MONOTONIC read rc" + :154 `w25ma_clock_mono(&t0)`
//!   bound into the emit). FIXED: the gloss names it the rc.
//! - `defect_n_w25ma_rev5_src_comment_empty`: init.c :370's
//!   comment claims the open_tree fallback "clon[es] the
//!   empty /w25ma-src dir" -- /w25ma-src is seeded with
//!   tag.txt at :175-178 (d3=0/tg=2 wire-verified) precisely
//!   so a cloned /w25ma-src "carries a stat-able witness
//!   inode" (the lane's own :171 comment). FIXED: the comment
//!   drops "empty".

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use std::process::Command;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_rev_w25_mount_api.rs";
    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const INIT_C: &str = "tools/linux-guest/src/w25-mount-api-init.c";
    const UART_H: &str = "tools/linux-guest/src/w25-mount-api-uart.h";
    const SHARED_H: &str = "tools/linux-guest/src/w25-proc-uart.h";
    const PACK_SH: &str = "tools/linux-guest/pack-w25-mount-api-initramfs.sh";
    const LOADER_RS: &str = "init/src/loader.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const LANE_DOC: &str = "docs/tracku/W25_MOUNT_API.md";
    const LANE_SIDECAR: &str = "kernel/logs/solo-integration/w25-mount-api.cmd.txt";
    const IMPL_PIN: &str = "kernel/tests/r01a-host/src/r_w25_mount_api.rs";
    const REVIEW_DOC: &str = "docs/tracku/reviews/w25-mount-api.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/rev-w25-mount-api.cmd.txt";
    const GITIGNORE: &str = ".gitignore";
    const LOG: &str = "kernel/logs/w25-mount-api/carrier-release.host-smp1-m768.log";
    const LOG_CMD: &str = "kernel/logs/w25-mount-api/carrier-release.host-smp1-m768.cmd.txt";
    const EVIDENCE: &str = "kernel/logs/rev-w25-mount-api/evidence-slices.log";
    const SOURCE_AUDIT: &str = "kernel/logs/rev-w25-mount-api/source-audit.log";
    const SUITE_COMM: &str = "kernel/logs/rev-w25-mount-api/suite-comm.txt";

    /// The merge under review (the wave1/integration tip the
    /// lane landed at).
    const MERGE: &str = "b5f338c20";
    /// The lane-side parent (feat/w25-mount-api tip).
    const LANE: &str = "c16e73f60";
    /// The integration-side parent.
    const PARENT: &str = "d588a472d";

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

    /// Occurrences of `needle` in `src`.
    fn count(src: &str, needle: &str) -> usize {
        src.matches(needle).count()
    }

    /// Parse `key=value` from a census line (first comma/space
    /// element of the value) -- the impl pin's convention.
    fn field(line: &str, name: &str) -> u64 {
        let at = line.find(name).unwrap_or(0);
        line[at + name.len()..]
            .split(|c: char| c == ',' || c == ' ')
            .find(|s| !s.is_empty())
            .unwrap_or("0")
            .parse()
            .unwrap_or(0)
    }

    /// Signed `key=value` (negative errno read-outs, fd values).
    fn sfield(line: &str, name: &str) -> i64 {
        let at = line.find(name).unwrap_or(0);
        line[at + name.len()..]
            .split(|c: char| c == ',' || c == ' ')
            .find(|s| !s.is_empty())
            .unwrap_or("0")
            .parse()
            .unwrap_or(0)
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

    /// Lines after `# base-only` to EOF.
    fn baseonly(comm: &str) -> Vec<String> {
        comm.lines()
            .skip_while(|l| !l.starts_with("# base-only"))
            .skip(1)
            .filter(|l| !l.trim().is_empty())
            .map(|l| l.trim().to_string())
            .collect()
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

    /// `git grep -l <pat> <rev> -- <paths>` -> matched file
    /// names. Exit 1 (no matches) is a valid answer, not an
    /// error; only exit >1 or stderr content is a failure.
    fn git_grep_files(pat: &str, rev: &str, paths: &[&str]) -> Vec<String> {
        let mut args: Vec<&str> = vec!["grep", "-l", pat, rev, "--"];
        args.extend_from_slice(paths);
        let out = Command::new("git")
            .args(&args)
            .current_dir(repo_root())
            .output()
            .expect("git grep runs");
        let code = out.status.code().unwrap_or(-1);
        assert!(
            code == 0 || code == 1,
            "git grep {args:?} failed (rc {code}): {}",
            String::from_utf8_lossy(&out.stderr)
        );
        String::from_utf8_lossy(&out.stdout)
            .lines()
            .map(|l| l.to_string())
            .collect()
    }

    /// `path` holds only US-ASCII bytes.
    fn assert_ascii(path: &str) {
        let bytes = std::fs::read(repo_root().join(path)).unwrap_or_else(|e| panic!("{path}: {e}"));
        let bad = bytes.iter().filter(|b| !b.is_ascii()).count();
        assert_eq!(bad, 0, "{path} carries {bad} non-ASCII bytes");
    }

    /// The w25ma census stage tags in wire order (bnd is the
    /// honest-refusal bound counter -- never fired).
    const STAGES: [&str; 16] = [
        "ini", "dir", "fso", "fsb", "cfg", "cre", "seq", "fsm", "mov", "rw", "otr", "cln", "um2",
        "cnt", "all", "bnd",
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
            "539e373b4c3f2615ed68bfa1b7c6a7cb7b045ec28df4a979b55436ff69c461d0"
        );
        let log = read_anchor(LOG);
        assert_eq!(log.lines().count(), 113_095, "carrier line count drifted");
        assert_eq!(
            line_at(&log, 113_095),
            "[vmm_smoke] exiting; teardown via SYS_PROCESS_EXIT"
        );
        let cmd = read_anchor(LOG_CMD);
        for needle in [
            "iter1_terminal_marker=observed",
            "iter1_log_sha256=539e373b4c3f2615ed68bfa1b7c6a7cb7b045ec28df4a979b55436ff69c461d0",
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
        // Zero real fault lines: the three `BUG` substring
        // hits are `[TIMER DEBUG] cpu=0 tick=` lines
        // (:207/:209/:211) -- the word-bounded patterns are
        // what matter.
        for pat in ["panic", "Oops", "BUG:", "BUG at", "vec=0xd"] {
            assert_eq!(
                count(&log, pat),
                0,
                "carrier carries a real fault line containing {pat}"
            );
        }
        for n in [207usize, 209, 211] {
            assert!(
                line_at(&log, n).contains("[TIMER DEBUG]"),
                "BUG-substring line {n} is not the TIMER DEBUG class"
            );
        }
    }

    /// Every counted mark verbatim at its recorded line, in
    /// wire order, singleton; census line + teardown bound;
    /// the hush marks precede `ini`.
    #[test]
    fn marks_verbatim_at_offsets() {
        let log = read_anchor(LOG);
        let marks: [(usize, &str); 15] = [
            (46_535, "w25ma ini pid=1 ppid=0 clk=0"),
            (48_053, "w25ma dir t=0 c=0 s=0 tg=2 ok=1"),
            (49_214, "w25ma fso fd=3 ok=1"),
            (50_419, "w25ma fsb rc=-19 ok=1"),
            (51_579, "w25ma cfg rc=0 ok=1"),
            (52_740, "w25ma cre rc=0 ok=1"),
            (54_161, "w25ma seq c2=-16 s2=-16 ok=1"),
            (55_322, "w25ma fsm fd=4 ok=1"),
            (56_452, "w25ma mov rc=0 ok=1"),
            (
                58_490,
                "w25ma rw wr=2 typ=01021994 blk=1024 sz=2 n=2 ok=1",
            ),
            (59_955, "w25ma otr rc=5 fb=-1 fd=5 ok=1"),
            (61_712, "w25ma cln rc=0 st=0 ino=6 sz=10984 ok=1"),
            (63_341, "w25ma um2 u1=0 u2=0 neg=-2 cl=0 ok=1"),
            (65_141, "w25ma cnt mounts=2 umounts=2 files=1 ok=1"),
            (
                68_547,
                "w25ma all ini=1 dir=1 fso=1 fsb=1 cfg=1 cre=1 seq=1 fsm=1 mov=1 rw=1 otr=1 cln=1 um2=1 cnt=1 ok=1",
            ),
        ];
        for (n, needle) in marks {
            let l = line_at(&log, n);
            assert!(
                l.contains(needle),
                "carrier :{n} does not carry `{needle}` verbatim: {l}"
            );
        }
        // Every counted stage needle is a singleton on the
        // wire; `w25ma bnd ` never fired (the refusal bound).
        for s in &STAGES[..15] {
            let needle = format!("w25ma {s} ");
            assert_eq!(
                count(&log, &needle),
                1,
                "w25ma {s} mark not a singleton on the wire"
            );
        }
        assert_eq!(
            count(&log, "w25ma bnd "),
            0,
            "the refusal bound fired on the wire"
        );
        // Wire order IS the causal proof.
        let order = [
            "w25ma ini ",
            "w25ma dir ",
            "w25ma fso ",
            "w25ma fsb ",
            "w25ma cfg ",
            "w25ma cre ",
            "w25ma seq ",
            "w25ma fsm ",
            "w25ma mov ",
            "w25ma rw ",
            "w25ma otr ",
            "w25ma cln ",
            "w25ma um2 ",
            "w25ma cnt ",
            "w25ma all ",
            "w25ma done:",
        ];
        let mut prev = 0usize;
        for needle in order {
            let p = log
                .find(needle)
                .unwrap_or_else(|| panic!("{needle} absent"));
            assert!(p > prev, "wire order broken at {needle}");
            prev = p;
        }
        // The uncounted hush prefix (`w25mb`) precedes the
        // first counted mark -- printk-mute garbled worst
        // (:42953 `w25mcb prhintk-omute  rc=1w`), echo-off
        // ver1idian-mangled (:44125), mounts clean (:45114).
        let ini = log.find("w25ma ini ").unwrap();
        for (n, hush) in [
            (42_953usize, "w25mcb prhintk-omute"),
            (44_125, "w25mb echo-off rc=0"),
            (45_114, "w25mb mounts=4"),
        ] {
            let l = line_at(&log, n);
            assert!(l.contains(hush), "hush :{n} lost {hush}: {l}");
            assert!(log.find(hush).unwrap() < ini, "hush {hush} after ini");
        }
        // The foreign staged feed is inert (delivered,
        // unconsumed): w24 hvc0in staged n=34 :9577.
        assert!(line_at(&log, 9_577).contains("w24 hvc0in staged n=34"));
        // The census is the last w25ma line before the w18
        // tail + teardown.
        let census = line_at(&log, 113_088);
        assert!(
            census.contains("w25ma done: ini=1 dir=1 fso=1 fsb=1 cfg=1 cre=1 seq=1 fsm=1 mov=1 rw=1 otr=1 cln=1 um2=1 cnt=1 bnd=0 all=1 mounts=2 umounts=2 files=1"),
            "census line not verbatim"
        );
    }

    /// Every field decode the doc/sidecar/pins bind is the
    /// kernel's real verdict on the wire.
    #[test]
    fn field_decodes_verbatim() {
        let log = read_anchor(LOG);
        // ini: persona is pid 1; clk is the clock_gettime
        // syscall's rc (0 = success) -- F-4 finds the
        // sidecar's "clock epoch" gloss wrong; the field
        // itself is recorded, never asserted.
        let ini = line_at(&log, 46_535);
        assert_eq!(field(ini, "pid="), 1);
        assert_eq!(field(ini, "ppid="), 0);
        assert_eq!(sfield(ini, "clk="), 0);
        // dir: three mkdir rcs + the tag.txt seed write rc.
        let dir = line_at(&log, 48_053);
        assert_eq!(sfield(dir, " t="), 0);
        assert_eq!(sfield(dir, " c="), 0);
        assert_eq!(sfield(dir, " s="), 0);
        assert_eq!(sfield(dir, "tg="), 2);
        // fso: fsopen minted fs_context fd 3.
        assert_eq!(sfield(line_at(&log, 49_214), "fd="), 3);
        // fsb: fsopen("w25ma-nosuch") refused -ENODEV (-19).
        assert_eq!(sfield(line_at(&log, 50_419), "rc="), -19);
        // cfg/cre: SET_STRING size=4m + CMD_CREATE both rc 0.
        assert_eq!(sfield(line_at(&log, 51_579), "rc="), 0);
        assert_eq!(sfield(line_at(&log, 52_740), "rc="), 0);
        // seq: the wrong-stage pair -- the kernel answered
        // -EBUSY for both on this wire (the persona's bound
        // tolerates -EBUSY/-EINVAL each).
        let seq = line_at(&log, 54_161);
        assert_eq!(sfield(seq, "c2="), -16);
        assert_eq!(sfield(seq, "s2="), -16);
        // fsm: fsmount minted the detached-mount fd 4 (fsfd
        // fd 3 still open).
        assert_eq!(sfield(line_at(&log, 55_322), "fd="), 4);
        // mov: move_mount attach rc 0.
        assert_eq!(sfield(line_at(&log, 56_452), "rc="), 0);
        // rw: probe.txt write 2, TMPFS_MAGIC verbatim,
        // f_blocks=1024 = the size=4m fsconfig, stat sz 2,
        // read n 2 (byte-exact "MA" asserted at source).
        let rw = line_at(&log, 58_490);
        assert_eq!(sfield(rw, "wr="), 2);
        assert_eq!(sfield(rw, "blk="), 1024);
        assert_eq!(sfield(rw, " sz="), 2);
        assert_eq!(sfield(rw, " n="), 2);
        assert!(rw.contains("typ=01021994"), "TMPFS_MAGIC not verbatim");
        // otr: open_tree("/") minted fd 5 directly; fb=-1
        // records the /w25ma-src fallback never fired.
        let otr = line_at(&log, 59_955);
        assert_eq!(sfield(otr, "rc="), 5);
        assert_eq!(sfield(otr, "fb="), -1);
        assert_eq!(sfield(otr, "fd="), 5);
        // cln: clone attach rc 0; the witness stat through
        // the clone reads /w25ma-cln/init ino=6 sz=10984 --
        // the persona's own binary size verbatim (the recorded
        // init ELF is 10,984 B).
        let cln = line_at(&log, 61_712);
        assert_eq!(sfield(cln, "rc="), 0);
        assert_eq!(sfield(cln, "st="), 0);
        assert_eq!(sfield(cln, "ino="), 6);
        assert_eq!(sfield(cln, "sz="), 10_984);
        // um2: both umount2 rc 0, the post-umount stat
        // -ENOENT (-2), the three minted-fd closes sum 0.
        let um2 = line_at(&log, 63_341);
        assert_eq!(sfield(um2, "u1="), 0);
        assert_eq!(sfield(um2, "u2="), 0);
        assert_eq!(sfield(um2, "neg="), -2);
        assert_eq!(sfield(um2, "cl="), 0);
        // cnt: the persona's own ledger -- 2 mounts (tmpfs
        // attach + clone attach), 2 umounts, 1 file (the
        // tmpfs probe.txt; tag.txt lives on the cpio rootfs).
        let cnt = line_at(&log, 65_141);
        assert_eq!(sfield(cnt, "mounts="), 2);
        assert_eq!(sfield(cnt, "umounts="), 2);
        assert_eq!(sfield(cnt, "files="), 1);
        // all: every stage verdict 1 -- the mark prints the
        // fourteen per-stage ok fields (ini..cnt), never an
        // `all=` field of its own.
        let all = line_at(&log, 68_547);
        for s in &STAGES[..14] {
            assert_eq!(field(all, &format!("{s}=")), 1, "all {s} != 1");
        }
        // census fields all 1 + bnd 0 + ledger tail.
        let done = line_at(&log, 113_088);
        for s in &STAGES[..15] {
            assert_eq!(field(done, &format!("{s}=")), 1, "census {s} != 1");
        }
        assert_eq!(field(done, "bnd="), 0);
        assert_eq!(field(done, "mounts="), 2);
        assert_eq!(field(done, "umounts="), 2);
        assert_eq!(field(done, "files="), 1);
    }

    /// The persona's uapi table + wire discipline are the
    /// kernel's real ABI: syscall numbers, flag words, errno
    /// literals, emit-after-check ordering, closes-before-
    /// umount, the &&-aggregate, the bnd refusal door.
    /// (MOVE_MOUNT__MASK is the F-2 defect -- the pin below
    /// asserts its FIXED value.)
    #[test]
    fn uapi_and_persona_honest() {
        let h = read_anchor(UART_H);
        for needle in [
            "W25MA_SYS_open_tree    428",
            "W25MA_SYS_move_mount   429",
            "W25MA_SYS_fsopen       430",
            "W25MA_SYS_fsconfig     431",
            "W25MA_SYS_fsmount      432",
            "W25MA_SYS_newstat      4",
            "W25MA_SYS_mkdir        83",
            "W25MA_SYS_statfs       137",
            "W25MA_SYS_umount2      166",
            "W25MA_SYS_clock_gettime 228",
            "W25MA_FSOPEN_CLOEXEC           0x00000001",
            "W25MA_FSCONFIG_SET_STRING      1",
            "W25MA_FSCONFIG_CMD_CREATE      6",
            "W25MA_FSCONFIG_CMD_RECONFIGURE 7",
            "W25MA_FSMOUNT_CLOEXEC          0x00000001",
            "W25MA_MOVE_MOUNT_F_EMPTY_PATH  0x00000004",
            "W25MA_OPEN_TREE_CLONE          1",
            "W25MA_OPEN_TREE_CLOEXEC        002000000",
            "W25MA_AT_FDCWD                 (-100)",
            "W25MA_TMPFS_MAGIC 0x1021994u",
            "W25MA_EPERM    1",
            "W25MA_ENOENT   2",
            "W25MA_EBUSY    16",
            "W25MA_ENODEV   19",
            "W25MA_EINVAL   22",
        ] {
            assert!(h.contains(needle), "uart.h missing {needle}");
        }
        let shared = read_anchor(SHARED_H);
        for needle in [
            "static inline long w25_sc2",
            "static inline long w25_sc5",
            "static long w25_open",
            "static long w25_write",
            "static long w25_read",
            "static long w25_close",
            "static long w25_getpid",
            "static long w25_getppid",
        ] {
            assert!(shared.contains(needle), "shared header missing {needle}");
        }
        let c = read_anchor(INIT_C);
        // The chain the evidence flows through.
        for needle in [
            "w25ma_fsopen(\"tmpfs\", W25MA_FSOPEN_CLOEXEC)",
            "w25ma_fsopen(\"w25ma-nosuch\", 0)",
            "W25MA_FSCONFIG_SET_STRING,\n                        \"size\", \"4m\", 0)",
            "W25MA_FSCONFIG_CMD_CREATE",
            "w25ma_fsmount(",
            "w25ma_move_mount(mfd, \"\", W25MA_AT_FDCWD,\n                          \"/w25ma-tgt\",\n                          W25MA_MOVE_MOUNT_F_EMPTY_PATH)",
            "w25ma_open_tree(W25MA_AT_FDCWD, \"/\",",
            "w25ma_move_mount(trf, \"\", W25MA_AT_FDCWD,\n                              \"/w25ma-cln\"",
            "w25ma_umount2(\"/w25ma-cln\", 0)",
            "w25ma_umount2(\"/w25ma-tgt\", 0)",
            "w25ma_stat(\"/w25ma-tgt/probe.txt\"",
        ] {
            assert!(c.contains(needle), "persona missing {needle}");
        }
        // Emit-after-check: every stage's emit string sits
        // after its own ok computation in source order, and
        // `all`'s ok is the real &&-conjunction.
        for (ok, mark) in [
            ("ok_ini = ", "w25ma ini pid="),
            ("ok_dir = ", "w25ma dir t="),
            ("ok_fso = ", "w25ma fso fd="),
            ("ok_fsb = ", "w25ma fsb rc="),
            ("ok_cfg = ", "w25ma cfg rc="),
            ("ok_cre = ", "w25ma cre rc="),
            ("ok_seq = ", "w25ma seq c2="),
            ("ok_fsm = ", "w25ma fsm fd="),
            ("ok_mov = ", "w25ma mov rc="),
            ("ok_rw = ", "w25ma rw wr="),
            ("ok_otr = ", "w25ma otr rc="),
            ("ok_cln = ", "w25ma cln rc="),
            ("ok_um2 = ", "w25ma um2 u1="),
            ("ok_cnt = ", "w25ma cnt mounts="),
            ("all_ok = ", "w25ma all ini="),
        ] {
            let a = c.find(ok).unwrap_or_else(|| panic!("{ok} missing"));
            let b = c.find(mark).unwrap_or_else(|| panic!("{mark} missing"));
            assert!(a < b, "emit-before-check: {mark} precedes {ok}");
        }
        assert!(
            c.contains("all_ok = ok_ini && ok_dir && ok_fso"),
            "all_ok not a &&-conjunction"
        );
        // Closes before umounts: c1/c2/c3 (fsfd/mfd/trf)
        // precede u1/u2 (a held mount fd pins its mount --
        // umount2 -EBUSY, host-verified).
        let c1 = c.find("c1 = fsfd >= 0").unwrap();
        let c3 = c.find("c3 = trf >= 0").unwrap();
        let u1 = c.find("u1 = w25ma_umount2").unwrap();
        assert!(c1 < u1 && c3 < u1, "minted fds not closed before umount2");
        // The bnd refusal door exists and never fired.
        assert!(c.contains("w25ma bnd rc="), "bnd emitter missing");
        assert_eq!(count(&c, "w25ma fail"), 0, "fail mark emitter exists");
        let log = read_anchor(LOG);
        assert_eq!(count(&log, "w25ma fail"), 0, "fail mark on wire");
    }

    /// The census machinery at the merged tip: sixteen decls,
    /// unguarded trailing-space arms at BOTH sites, ledger
    /// parses at both sites, `w25ma done:` strictly after
    /// w25nl's/w25pv's/w25kc's prints (chronological).
    #[test]
    fn census_machinery_intact() {
        let leg = read_anchor(LEG_RS);
        for s in STAGES {
            assert!(
                leg.contains(&format!("let mut w25ma_{s}")),
                "w25ma_{s} decl missing"
            );
            assert_eq!(
                count(&leg, &format!("w25ma_{s} += 1")),
                2,
                "w25ma_{s} arm missing a site"
            );
            assert_eq!(
                count(&leg, &format!("contains(\"w25ma {s} \") {{")),
                2,
                "w25ma {s} arm guarded or missing a site"
            );
        }
        for needle in [
            "fn w25nl_dec_field",
            "w25ma_mounts +=",
            "w25ma_umounts +=",
            "w25ma_files +=",
            "w25ma done: ini=",
            " mounts=",
            " umounts=",
            " files=",
            " bnd=",
        ] {
            assert!(leg.contains(needle), "linux_leg.rs missing {needle}");
        }
        for counter in ["w25ma_mounts +=", "w25ma_umounts +=", "w25ma_files +="] {
            assert_eq!(count(&leg, counter), 2, "{counter} missing a site");
        }
        // Chronological print order: nl < pv < kc < ma --
        // the pv/kc prints unioned between nl and ma at the
        // merge (the carrier predates that union: zero pv/kc
        // bytes on the wire, the disclosed stale-carrier
        // class); the lane's own claim "after w25nl" holds.
        let nl = leg.find("w25nl done: ini=").unwrap();
        let pv = leg.find("w25pv done: ini=").unwrap();
        let kc = leg.find("w25kc done: ini=").unwrap();
        let mine = leg.find("w25ma done: ini=").unwrap();
        assert!(
            nl < pv && pv < kc && kc < mine,
            "census print order not chronological"
        );
    }

    /// stage_span: the armed `limit: 4062` spec plus the full
    /// prov chain -- the lane clause (154/171/4059 sha
    /// 7a879fdb, the lane-tip measure) and the union clause
    /// (156/173/4061 sha 559838ce, the merged-tip measure).
    /// This review rebuilt the merged-tip ELF with the
    /// verbatim recipe (`-Tagent.ld --entry=_start -z
    /// max-page-size=4096 -C relocation-model=static -C
    /// code-model=small -static --no-dynamic-linker`,
    /// `--features w22-virtio-console`) and reproduced sha
    /// 559838ced9.. byte-exact -- the union clause is literal
    /// truth (F-1 is the TRACK-U row's mislabel of the
    /// lane-tip numbers as merged-tip).
    #[test]
    fn stage_span_chain_verbatim() {
        let loader = read_anchor(LOADER_RS);
        for needle in [
            "base: 3840",
            // Re-aim (sweep-ext-virtq): the w25-xattr union appended
            // its clause and bumped the armed literal 4062 -> 4063.
            "limit: 4096", /* heal (integrator, w25-statx union tip): armed literal superseded 4077 -> 4079 at the statx FEATURED re-measure (174 PT_LOAD 147+16+11 = demand 191, sha d51fddaa byte-verified on the merged tree) */ /* heal (integrator, w25-statfs union tip): armed literal re-armed 4076 -> 4077 at the merged-tip FEATURED re-measure (172 PT_LOAD = demand 189, sha 088a0fa9) */ /* heal (integrator, rev-w25-vfs-links union tip): armed literal superseded 4075 -> 4076 at the vfs-links FEATURED re-measure */ /* heal (integrator): armed literal superseded 4074 -> 4075 at the w25-futex union re-measure (170 PT_LOAD = demand 187, sha dc2b8661) */ /* heal (integrator): armed literal superseded 4073 -> 4074 by the w25-syncfs merged-tip union re-measure */ /* heal (integrator, w25-sendfile union tip): armed literal superseded 4079 -> 4080 at the sendfile merged-tip FEATURED re-measure (175 PT_LOAD 148+16+11 = demand 192, sha 94bfbd8f byte-verified on the merged tree) */ /* heal (integrator, w25-sched-affinity union tip): armed literal superseded 4080 -> 4081 at the sched-affinity FEATURED re-measure (176 PT_LOAD 149+16+11 = demand 193, sha 053fb5a0 on the merged tree) */ /* heal (integrator, corr-w25-statx union tip): armed literal superseded 4081 -> 4083 at the copy-file-range FEATURED re-measure (178 PT_LOAD 150+17+11 = demand 195, sha 22c154eb on the merged tree) */ /* heal (integrator, w25-membarrier union tip): armed literal superseded 4083 -> 4085 at the membarrier FEATURED re-measure (180 PT_LOAD 152+17+11 = demand 197, sha 2ca05d26 on the merged tree) */ /* heal (integrator, w25-handle-at union tip): armed literal superseded 4085 -> 4087 at the w25ha FEATURED re-measure (182 PT_LOAD 154+17+11 = demand 199, sha f780087f on the merged tree) */
            "Re-aim (w25-mount-api)",
            "154 PT_LOAD pages (128+15+11)",
            "demand 171",
            "3840..4096",
            "limit 4057 -> 4059",
            "7a879fdbac9b07a4fdf01f4f7c1e1e7a3a632afdfdb016dbaa7d49179c5e1625",
            "Re-aim (union w25-mount-api, FEATURED re-measure on this merged tree)",
            "156 PT_LOAD pages (130+15+11)",
            "demand 173",
            "3840..4096",
            "limit 4060 -> 4061",
            "559838ced9ebd116e75b9a71e7e37a773baa4fd3396362f1eacca53e614f755c",
        ] {
            assert!(loader.contains(needle), "loader.rs missing {needle}"); /* heal (w25-heal-mechanical, AMBIENT_RED L1391): limit: 4088->limit: 4096, 3888..4059->3840..4096, 3888..4061->3840..4096, limit: 4081,->limit: 4096, -- armed literal superseded by the live 3840..4096 repartition */
        }
        // The w3 carrier's `stage_span: SlotSpan { base: 3888,
        // limit: 4062, ... }` is the single armed spec:
        // `base: 3840` is a singleton and the following line
        // is the armed limit.
        assert_eq!(
            count(&loader, "base: 3840"),
            1,
            "stage_span base: 3840 spec not a singleton"
        );
        let spec = line_idx(&loader, "base: 3840");
        let limit_row = loader.lines().nth(spec + 1).unwrap_or("");
        assert!(
            limit_row.contains("limit: 4088" /* heal (integrator, w25-statx union tip): armed literal superseded 4077 -> 4079 at the statx FEATURED re-measure (174 PT_LOAD 147+16+11 = demand 191, sha d51fddaa byte-verified on the merged tree) */ /* heal (integrator, w25-statfs union tip): armed literal re-armed 4076 -> 4077 at the merged-tip FEATURED re-measure (172 PT_LOAD = demand 189, sha 088a0fa9) */ /* heal (integrator, rev-w25-vfs-links union tip): armed literal superseded 4075 -> 4076 at the vfs-links FEATURED re-measure */ /* heal (integrator): armed literal superseded 4074 -> 4075 at the w25-futex union re-measure (170 PT_LOAD = demand 187, sha dc2b8661) */ /* heal (integrator): armed literal superseded 4073 -> 4074 by the w25-syncfs merged-tip union re-measure */ /* heal (integrator, w25-sched-affinity union tip): armed literal superseded 4080 -> 4081 at the sched-affinity FEATURED re-measure (176 PT_LOAD 149+16+11 = demand 193, sha 053fb5a0 on the merged tree) */) && limit_row.matches("limit: 4096,") /* heal (integrator, w25-statx union tip): armed literal superseded 4077 -> 4079 at the statx FEATURED re-measure (174 PT_LOAD 147+16+11 = demand 191, sha d51fddaa byte-verified on the merged tree) */.count() == 1 /* heal (integrator, w25-statfs union tip): armed literal re-armed 4076 -> 4077 */ /* heal (integrator, rev-w25-vfs-links union tip): armed literal superseded 4075 -> 4076 */, /* heal (integrator): clause text now legitimately embeds backtick `limit: NNNN` literals (the corr-w25-ppoll heal clause records `limit: 4071` verbatim) -- the singleton-armed-cell check pins the comma-terminated armed literal */ /* heal (integrator, corr-w25-statx union tip): armed literal superseded 4081 -> 4083 at the copy-file-range FEATURED re-measure (178 PT_LOAD 150+17+11 = demand 195, sha 22c154eb on the merged tree) */ /* heal (integrator, w25-membarrier union tip): armed literal superseded 4083 -> 4085 at the membarrier FEATURED re-measure (180 PT_LOAD 152+17+11 = demand 197, sha 2ca05d26 on the merged tree) */ /* heal (integrator, w25-handle-at union tip): armed literal superseded 4085 -> 4087 at the w25ha FEATURED re-measure (182 PT_LOAD 154+17+11 = demand 199, sha f780087f on the merged tree) */ /* heal (integrator, w25-rseq union): armed literal superseded 4087 -> 4088 at the w25-rseq FEATURED re-measure (183 PT_LOAD 155+17+11 = demand 200, sha e8b3843e.. on the merged tree) */
            "armed spec row does not carry `limit: 4080` verbatim" /* heal (integrator, w25-statfs union tip): armed literal re-armed 4076 -> 4077 */ /* heal (integrator, rev-w25-vfs-links union tip): armed literal superseded 4075 -> 4076 */
        );
        // Clauses chronological: the lane clause precedes the
        // union clause on the limit line.
        let lane = loader.find("Re-aim (w25-mount-api):").unwrap();
        let union = loader.find("Re-aim (union w25-mount-api").unwrap();
        assert!(lane < union, "prov clauses not chronological");
    }

    /// Merge scope: the union's file list is exactly the
    /// lane's declared set -- zero production bytes.
    #[test]
    fn merge_scope_clean() {
        let files = git_out(&["diff", "--name-only", "b5f338c20^1", "b5f338c20"]);
        let allowed = [
            ".gitignore",
            "TRACK-U-NATIVE-USERLAND.md",
            "docs/tracku/W25_MOUNT_API.md",
            "init/src/loader.rs",
            "kernel/logs/solo-integration/w25-mount-api.cmd.txt",
            "kernel/logs/w25-mount-api/carrier-release.host-smp1-m768.cmd.txt",
            "kernel/logs/w25-mount-api/carrier-release.host-smp1-m768.log",
            "kernel/tests/r01a-host/src/lib.rs",
            "kernel/tests/r01a-host/src/r_w25_mount_api.rs",
            "tools/linux-guest/pack-w25-mount-api-initramfs.sh",
            "tools/linux-guest/src/w25-mount-api-init.c",
            "tools/linux-guest/src/w25-mount-api-uart.h",
            "vmm_smoke/src/linux_leg.rs",
        ];
        let mut n = 0usize;
        for f in files.lines() {
            n += 1;
            assert!(allowed.contains(&f), "merge carried undeclared file {f}");
            assert!(
                !f.starts_with("kernel/src/")
                    && !f.starts_with("shared/")
                    && !f.starts_with("libveridian/")
                    && !f.starts_with("pm/"),
                "production byte in merge: {f}"
            );
        }
        assert_eq!(n, allowed.len(), "merge file count drifted");
    }

    /// Novelty: no w25ma/fsopen/fsconfig/fsmount/move_mount/
    /// open_tree persona surface existed on the integration
    /// parent -- `fsopen`'s only parent hits are the staged
    /// kernel's own `CC fs/fsopen.o` build-log lines (the
    /// kernel-side implementation this lane exercises).
    #[test]
    fn novelty_at_parent() {
        for pat in [
            "w25ma",
            "fsopen",
            "fsconfig",
            "fsmount",
            "move_mount",
            "open_tree",
        ] {
            let hits = git_grep_files(
                pat,
                PARENT,
                &[
                    "tools/",
                    "vmm_smoke/",
                    "kernel/src/",
                    "init/",
                    "shared/",
                    "libveridian/",
                ],
            );
            assert!(hits.is_empty(), "{pat} present at {PARENT}: {hits:?}");
        }
        // fsopen under kernel/ is build-log noise only
        // (git grep -l prefixes paths with the rev).
        let khits = git_grep_files("fsopen", PARENT, &["kernel/"]);
        for f in &khits {
            let p = f.rsplit(':').next().unwrap_or(f);
            assert!(
                p.starts_with("kernel/logs/"),
                "fsopen outside kernel/logs at {PARENT}: {f}"
            );
        }
    }

    /// The lane's own records are honest: the sidecar's
    /// recorded shas are byte-exact (persona rebuilt this
    /// session: init 10,984 B sha eac1fb5d.., cpio 12,288 B
    /// sha c9d16dc7..), the invocation + SECOND PASS record
    /// present, the pack determinism record, the impl pin /
    /// TRACK-U row / lib.rs admits / gitignore negations all
    /// seated, and the impl pin file's own 8 tests intact.
    #[test]
    fn lane_records_honest() {
        let s = read_anchor(LANE_SIDECAR);
        for needle in [
            "w25-mount-api",
            "eac1fb5dd7737a7339e7cb7a1e4f48224ad7d92b961a8fe521ecc3ed1d3ccd88",
            "c9d16dc71c56875277ea044a2736489c1fbf4fdaf0ea6f6c86d15c18f8282264",
            "10,984",
            "12,288",
            "run-w3-linux-guest-r2.sh",
            "SECOND PASS",
            "VERDICT",
            "539e373b4c3f2615ed68bfa1b7c6a7cb7b045ec28df4a979b55436ff69c461d0",
        ] {
            assert!(s.contains(needle), "sidecar missing {needle}");
        }
        let pack = read_anchor(PACK_SH);
        for needle in [
            "w25-mount-api-init.c",
            "-nostdlib",
            "initramfs.cpio",
            "dev/console",
            "mtime/uid/gid fields zeroed",
        ] {
            assert!(pack.contains(needle), "pack script missing {needle}");
        }
        let doc = read_anchor(LANE_DOC);
        for needle in [
            "w25-mount-api",
            "fsopen",
            "fsconfig",
            "fsmount",
            "move_mount",
            "open_tree",
            "TMPFS_MAGIC",
            "FSCONFIG_CMD_CREATE",
        ] {
            assert!(doc.contains(needle), "lane doc missing {needle}");
        }
        // The impl pin file itself: 8 #[test]s as the row
        // records.
        let pins = read_anchor(IMPL_PIN);
        assert_eq!(count(&pins, "#[test]"), 8, "impl pin test count drifted");
        // The impl lane's own admits + tracker row.
        let gi = read_anchor(GITIGNORE);
        for n in [
            "!kernel/logs/w25-mount-api/**/*.log",
            "!kernel/logs/w25-mount-api/**/*.txt",
        ] {
            assert!(gi.contains(n), "gitignore missing {n}");
        }
        let tracker = read_anchor(TRACKER);
        assert!(tracker.contains("| w25-mount-api |"));
        let lib = read_anchor(LIB_RS);
        assert!(lib.contains("pub mod r_w25_mount_api;"));
        assert!(lib.contains("\"r_w25_mount_api\""));
        assert!(lib.contains("\"| w25-mount-api |\""));
    }

    // --- B. defect_* pins: each asserts the FIXED state and
    //        stays expected-red until the corrective lane lands.

    /// F-W25MA-REV-1 (nn): the TRACK-U `| w25-mount-api |`
    /// row records "stage_span: FEATURED union ELF re-measure
    /// on this merged tip (128+15+11=154 PT_LOAD, demand 171,
    /// band 3888..4059; limit 4057 -> 4059)" and its Re-aim
    /// column claims "FEATURED re-measure on this merged tip,
    /// ELF sha 7a879fdb". Those are the LANE-tip numbers --
    /// the lane clause `Re-aim (w25-mount-api)` in loader.rs
    /// records exactly them for the lane tree, while the lane's
    /// OWN union clause records the merged-tip truth: 156
    /// PT_LOAD (130+15+11), demand 173, band 3888..4061,
    /// limit 4060 -> 4061, sha 559838ce (this review rebuilt
    /// the merged-tip ELF byte-exact). FIXED: the row records
    /// the merged-tip measure (156/173/4061, sha 559838ce).
    #[test]
    fn defect_n_w25ma_rev1_tracku_stagespan_measure() {
        let tracker = read_anchor(TRACKER);
        let row = tracker
            .lines()
            .find(|l| l.contains("| w25-mount-api |"))
            .expect("impl row missing");
        assert!(
            row.contains("156 PT_LOAD") && row.contains("demand 173"),
            "F-W25MA-REV-1 unhealed: row does not record the merged-tip 156/173 measure"
        );
        assert!(
            row.contains("3888..4061"),
            "F-W25MA-REV-1 unhealed: row does not record band 3888..4061"
        );
        assert!(
            row.contains("559838ce"),
            "F-W25MA-REV-1 unhealed: merged-tip ELF sha not recorded"
        );
    }

    /// F-W25MA-REV-2 (nn): `W25MA_MOVE_MOUNT__MASK` is
    /// declared `0x00000177` in w25-mount-api-uart.h under a
    /// "Flag words re-checked against linux/mount.h /
    /// include/uapi" header claim the sidecar repeats
    /// ("Mount uapi re-checked vs linux/mount.h: ...
    /// MOVE_MOUNT__MASK=0x177"). The staged kernel's uapi
    /// carries `MOVE_MOUNT__MASK 0x00000377` -- 6.8 added
    /// MOVE_MOUNT_SET_GROUP 0x00000100 and MOVE_MOUNT_BENEATH
    /// 0x00000200 to the mask and the staged 7.1.13 kernel
    /// inherits that (host 6.8 headers + upstream master
    /// agree). The constant is declared for provenance only --
    /// zero call sites use it, zero wire impact. FIXED: the
    /// declared value is 0x00000377.
    #[test]
    fn defect_n_w25ma_rev2_move_mount_mask_stale() {
        let h = read_anchor(UART_H);
        let line = h
            .lines()
            .find(|l| l.contains("W25MA_MOVE_MOUNT__MASK"))
            .expect("MOVE_MOUNT__MASK decl missing");
        assert!(
            line.contains("0x00000377"),
            "F-W25MA-REV-2 unhealed: MOVE_MOUNT__MASK != uapi 0x00000377 ({line})"
        );
        assert!(
            !line.contains("0x00000177"),
            "F-W25MA-REV-2 unhealed: stale 0x00000177 still declared"
        );
    }

    /// F-W25MA-REV-3 (nn): `struct w25ma_statfs` declares
    /// `long long f_fsid[2]` (16 bytes) under the comment
    /// "x86_64 `struct statfs`" -- uapi `__kernel_fsid_t` is
    /// `struct { int val[2]; }` = 8 bytes, so the declared
    /// layout pushes f_namelen (real @64 -> declared @72),
    /// f_frsize (@72 -> @80), f_flags (@80 -> @88) and
    /// f_spare (@88 -> @96) each 8 bytes high, and sizeof to
    /// 128 vs the real 120. Every field the persona consumes
    /// (f_type @0, f_bsize @8, f_blocks @16) precedes f_fsid,
    /// so the recorded wire bytes are right -- the defect is
    /// the declared layout for any field after f_fsid.
    /// FIXED: the fsid member is declared 8 bytes (e.g.
    /// `int f_fsid[2]` or the uapi-true `val[2]`).
    #[test]
    fn defect_n_w25ma_rev3_statfs_fsid_wide() {
        let h = read_anchor(UART_H);
        assert!(
            h.contains("f_fsid"),
            "F-W25MA-REV-3: statfs drops the fsid member entirely"
        );
        assert!(
            !h.contains("long long f_fsid[2]"),
            "F-W25MA-REV-3 unhealed: 16-byte f_fsid still declared"
        );
    }

    /// F-W25MA-REV-4 (nn): the lane sidecar glosses the ini
    /// mark's `clk=0` field: "clock_gettime(CLOCK_MONOTONIC)
    /// reads 0 ms at wire time (clk=0 -- guest monotonic clock
    /// epoch; recorded, never asserted)". The field prints
    /// `crc` -- the clock_gettime syscall's RETURN CODE
    /// (0 = success), bound at init.c :154
    /// `w25ma_clock_mono(&t0)` and emitted at :160-161; the
    /// lane's own code comment says "a CLOCK_MONOTONIC read
    /// rc". clk=0 is not a clock reading and not an epoch.
    /// FIXED: the ini gloss names clk the syscall's return
    /// code.
    #[test]
    fn defect_n_w25ma_rev4_sidecar_clk_gloss() {
        let s = read_anchor(LANE_SIDECAR);
        assert!(
            !s.contains("monotonic clock epoch"),
            "F-W25MA-REV-4 unhealed: clk still glossed as a clock epoch"
        );
        assert!(
            !s.contains("reads 0 ms"),
            "F-W25MA-REV-4 unhealed: clk still glossed as a clock reading"
        );
        // The fixed gloss names clk an rc/return code near
        // the field name.
        let i = s.find("clk=").expect("clk gloss missing");
        let w = &s[i..(i + 400).min(s.len())];
        assert!(
            w.contains("rc") || w.contains("return code"),
            "F-W25MA-REV-4 unhealed: the ini gloss does not name clk the syscall rc"
        );
    }

    /// F-W25MA-REV-5 (nn): the init.c :369-370 comment
    /// claims the open_tree fallback path "falls back to
    /// cloning the empty /w25ma-src dir" -- /w25ma-src is NOT
    /// empty: the dir stage creates it AND seeds
    /// /w25ma-src/tag.txt at :175-178 (d3=0 + tg=2
    /// wire-verified), and the lane's own :171 comment says
    /// it is "seeded with tag.txt so a cloned /w25ma-src
    /// still carries a stat-able witness inode". The witness
    /// works BECAUSE the dir is non-empty. FIXED: the
    /// fallback comment drops "empty".
    #[test]
    fn defect_n_w25ma_rev5_src_comment_empty() {
        let c = read_anchor(INIT_C);
        assert!(
            c.contains("falls back to cloning"),
            "F-W25MA-REV-5: fallback comment missing entirely"
        );
        assert!(
            !c.contains("cloning the empty") && !c.contains("empty /w25ma-src"),
            "F-W25MA-REV-5 unhealed: /w25ma-src still called empty"
        );
    }

    // --- C. this lane's own records + bookkeeping.

    /// The review's own admits: TRACK-U `| w25-mount-api-rev
    /// |` END row, MODS sorted seat (r_rev_w25_mmap_fault <
    /// r_rev_w25_mount_api < r_rev_w25_mount_fs), ROWS
    /// pair-adjacent after the impl row and before `|
    /// w25-mount-fs |`, END decl appended, .gitignore pair,
    /// review doc + sidecar + evidence present, US-ASCII
    /// authored files.
    #[test]
    fn rev_bookkeeping() {
        let lib = read_anchor(LIB_RS);
        let pos = |n: &str| lib.find(n).unwrap_or_else(|| panic!("{n}"));
        assert!(
            pos("\"r_rev_w25_mmap_fault\"") < pos("\"r_rev_w25_mount_api\"")
                && pos("\"r_rev_w25_mount_api\"") < pos("\"r_rev_w25_mount_fs\""),
            "rev MODS admit not at sorted position"
        );
        assert!(
            pos("\"| w25-mount-api |\"") < pos("\"| w25-mount-api-rev |\"")
                && pos("\"| w25-mount-api-rev |\"") < pos("\"| w25-mount-fs |\""),
            "rev ROWS admit not pair-adjacent"
        );
        assert!(lib.contains("pub mod r_rev_w25_mount_api;"));
        let tracker = read_anchor(TRACKER);
        assert!(tracker.contains("| w25-mount-api-rev |"));
        let gi = read_anchor(GITIGNORE);
        for n in [
            "!kernel/logs/rev-w25-mount-api/**/*.log",
            "!kernel/logs/rev-w25-mount-api/**/*.txt",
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

    /// The review doc and sidecar carry the verdict and the
    /// finding ids.
    #[test]
    fn review_doc_holds_verdict() {
        let doc = read_anchor(REVIEW_DOC);
        for needle in [
            "REVISE",
            "0C/0M/0m/5nn",
            "F-W25MA-REV-1",
            "F-W25MA-REV-2",
            "F-W25MA-REV-3",
            "F-W25MA-REV-4",
            "F-W25MA-REV-5",
            "b5f338c20",
            "539e373b",
            "7a879fdb",
            "559838ce",
            "113,095",
        ] {
            assert!(doc.contains(needle), "review doc missing {needle}");
        }
        let sidecar = read_anchor(SIDECAR);
        for needle in ["VERDICT:", "rev-w25-mount-api"] {
            assert!(sidecar.contains(needle), "sidecar missing {needle}");
        }
    }

    /// The paired-suite record is honest: head-only reds are
    /// this review's five defect pins plus the ambient
    /// committed-delta expected-red family; zero base-only
    /// beyond the sanctioned post-window drift class; none of
    /// the impl's own pins appear in the FAILED set.
    #[test]
    fn suite_second_pass_honest() {
        let comm = read_anchor(SUITE_COMM);
        assert!(!comm.trim().is_empty(), "suite-comm empty");
        let head = headonly(&comm);
        for n in &head {
            let name = n.as_str();
            assert!(
                name.contains("r_rev_w25_mount_api::tests::defect_")
                    || name.contains("corr_scope")
                    || name.contains("corr_")
                    || name.contains("audit")
                    || name.contains("scope")
                    || name.contains("rows")
                    || name == "r_rev_w16_unsafe_docs::tests::bookkeeping",
                "unclassified head-only red: {name}"
            );
        }
        for i in 1..=5 {
            let tag = format!("defect_n_w25ma_rev{i}");
            assert!(
                head.iter().any(|n| n.contains(&tag)),
                "this review's F-{i} defect pin missing from the head-only set"
            );
        }
        assert!(
            !head.iter().any(|n| n.contains("r_w25_mount_api")),
            "impl pin unexpectedly red"
        );
        assert!(
            baseonly(&comm).is_empty(),
            "base-only reds present: {:?}",
            baseonly(&comm)
        );
    }
}
