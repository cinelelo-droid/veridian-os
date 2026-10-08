//! Lane `rev-w25-syncfs`: the hostile independent review of
//! `feat/w25-syncfs` (merged at `df29843dd` onto
//! `wave1/integration`; merge parents `a0a995cbd` integration /
//! `9d858e44c` lane tip; lane-authored window
//! `901c0cade..9d858e44c` = the single lane commit `9d858e44c`;
//! doc `docs/tracku/W25_SYNCFS.md`; carrier
//! `kernel/logs/w25-syncfs/carrier-release.host-smp1-m768.log`).
//!
//! Review-only: this file, the lib.rs sorted MODS insert + the
//! pair-adjacent ROWS insert + the END decl, the TRACK-U END row,
//! `docs/tracku/reviews/w25-syncfs.md`, the
//! `kernel/logs/rev-w25-syncfs/` evidence dir, the
//! `kernel/logs/solo-integration/rev-w25-syncfs.cmd.txt`
//! sidecar, and the `.gitignore` negations are this lane's
//! surfaces. ZERO production bytes (kernel/src, shared,
//! libveridian, vmm_smoke, init/src, tools) -- the pins read
//! them, never write them.
//!
//! **REVISE -- 0C/0M/0m/5nn** (see
//! `docs/tracku/reviews/w25-syncfs.md`).
//!
//! Re-derived TRUE (all green pins below):
//! - merge identity: `df29843dd` is the w25-syncfs merge
//!   (parents `a0a995cbd` + `9d858e44c`); the lane-authored
//!   window `901c0cade..9d858e44c` touches zero
//!   kernel/src/shared/libveridian bytes; the merge-side window
//!   `a0a995cbd..df29843dd` adds exactly the seventeen
//!   sanctioned files (the identical set the lane authored --
//!   .gitignore, TRACK-U, lane doc, loader armed-cell clause,
//!   sidecar, carrier .log+.cmd.txt, comm-head-only/healed +
//!   suite base/head snapshots, lib.rs, impl pin file, pack
//!   script, persona .c, door .h, linux_leg.rs);
//! - carrier identity byte-exact: the committed log is 117,720
//!   lines, sha256
//!   `10488a1af3ce16bfe2996bb111bce7cd8347a67cac8423a37a6b80d25aae6dcf`,
//!   identical to the `.cmd.txt`'s own `iter1_log_sha256`;
//!   terminal marker is the last line (:117720);
//!   `marker_misses=0`, `exit_status=0`; zero
//!   panic/BUG/Oops/unhandled-fault lines anywhere;
//! - all seventeen sidecar needle offsets reproduce byte-exact
//!   (:48180 ini -> :73193 all -> `w25fs done:` :117712), the
//!   two landed `w25fy` hush marks verbatim (:45792 echo-off
//!   under the byte-mangled `ver1idian` prefix, :46781
//!   mounts=0; the printk-mute mark never landed, as disclosed),
//!   every mark a singleton, zero `w25fs fail ` occurrences;
//! - every field decode in the sidecar's wire read-out is the
//!   kernel's own verdict verbatim (ini pid=1 ppid=0; wrt fd=3
//!   rc=64; syf/sf2/srb/bsf rc=0; rbk rc=64 n=64 eq=1; srw
//!   wr=64; ebd rc=-9 eiv rc=-22; mnt dev=vda1 fstype=ext4 rw=1
//!   hit=1 tr=0 pd=253:1 ps=128 pz=2048; bwr fd=4 rc=27; brd
//!   sec=44 eq=1; umn cbf=1 post=2; cls u=2; cnt sf=4 sr=3
//!   fl=2; all-ones aggregate; census `sf=4 sr=3 fl=2 img=1
//!   gen=0 bsk=172 bref=0`);
//! - census machinery: `w25fs_dec_field` :11230, twenty counter
//!   decls :14125-14146, seventeen unguarded arms at BOTH the
//!   THR-line drain :19299-19350 AND the tail-flush pending-line
//!   mirror :25567-25618 (34 arm sites), sf/sr/fl dec_field
//!   parses at both sites, `w25fs done:` print :28644 after
//!   `w25pp done:` :28447 in source order, `bsk=`/`bref=`
//!   backing-scan machinery :28622-28642;
//! - persona wiring: 4 syncfs doors (syf, ebd, sf2, bsf), 3
//!   sync_file_range doors (srw, eiv, srb), 2 flush
//!   confirmations (rbk eq + brd eq) == sf=4/sr=3/fl=2 ledger
//!   self-checked before emit; emit-after-check everywhere;
//!   `fail` parks before HALT and cannot alias a counted mark;
//! - uapi constants: syncfs=306 sync_file_range=277
//!   umount2=166 pread64=17 pwrite64=18 in the lane-local
//!   header, mount=165 via the shared proc ABI;
//!   SYNC_FILE_RANGE_WRITE/WAIT_BEFORE/WAIT_AFTER=2/1/4
//!   (WRITE_AND_WAIT=7); EBADF=9 EINVAL=22;
//! - stage_span chain: armed cell `base: 3840, limit: 4074`,
//!   both clauses verbatim in-chain -- the grafted lane clause
//!   (167 PT_LOAD = demand 184, band 3888..4072, sha
//!   `e3124bdd...`) and the honest integrator clause (169
//!   PT_LOAD = demand 186, sha `dc9e2373...`); all three
//!   rebuilds reproduced byte-exact on this session's VM;
//! - pack script: git index mode 100755; verbatim re-run on
//!   this tree reproduces the recorded cpio sha256
//!   `ee8c236a...` byte-exact (init `ecbee2e7...`, fs.img
//!   `cf7a7f28...`, entry `0x402186`, mode 0755);
//! - host-kernel probe (this box, real Linux 6.8.0-1061-aws):
//!   syncfs(fd) -> 0, syncfs(bad-fd) -> -EBADF(9),
//!   sync_file_range(WRITE) -> 0, sync_file_range(WRITE_AND_
//!   WAIT) -> 0, bad-flag 0x8 -> -EINVAL(22) -- every claimed
//!   door semantic real-kernel-true;
//! - foreign census state on the run's own wire: the lane's
//!   claimed nonzeros (w14/w22/w25 media, w14 blk) are real,
//!   but the "all-zero" sweep is falsified by w25gr's queue
//!   counters, w25rtc's ambient counters, and w25mf's u64::MAX
//!   sentinels (F-4);
//! - bookkeeping: TRACK-U row `| w25-syncfs |` at file END,
//!   lib.rs MODS sorted + END decl + sidecar present +
//!   .gitignore +2 negations + all authored files ASCII;
//! - guest kernel choice: the carrier's own boot banner reads
//!   `Linux version 7.1.13 (buildroot@buildroot)` built by
//!   Buildroot 2026.08 gcc 15.3.0 -- the committed Alpine
//!   payload in-tree is the unrelated 6.6.14-0-virt.
//!
//! Findings (expected-red `defect_*` pins until a corr lane
//! heals them):
//! - F-W25FS-REV-1 (nn): the sidecar's ambient-census block
//!   pairs the w22/w25/w14 blk done lines with fabricated
//!   offsets (:117620/:117621/:117622 -- seven lines early; the
//!   real lines are :117627/:117628/:117629 and the claimed
//!   ones hold w15 blk / w22 b2 / w22 img wb traffic).
//! - F-W25FS-REV-2 (nn): the lane doc's image-geometry literals
//!   are falsified three ways -- "disk.img (1 MiB, 2048
//!   sectors)" (the committed image is 1,114,112 B = 2,176
//!   sectors), "partition ... length 1920 sectors" (the MBR
//!   entry and the kernel's own wire `pz=2048` both say 2048),
//!   and "sectors 128..2047" (the fs spans 128..2175).
//! - F-W25FS-REV-3 (nn): the grafted lane clause labels the
//!   lane-tip ELF sha "merged-tip" (F-W25FA-REV-1's label
//!   facet only -- the integrator clause arms the band
//!   honestly).
//! - F-W25FS-REV-4 (nn): "siblings' persona census rows stay
//!   all-zero post-check" falsified by w25gr/w25rtc/w25mf on
//!   the same run.
//! - F-W25FS-REV-5 (nn): the merge's own supersession cascade
//!   left two foreign pins red on the merged tree -- the
//!   f32819248 heal missed mremap's w25mr arm-site literals
//!   (still 18878/25094; real 18966/25243) and
//!   w10-guest-tick's TRACK-U row census (still 984; merged
//!   tree carries 985).
//! - F-W25FS-REV-3 (nn): the grafted lane clause claims the
//!   union ELF was "re-measured on this merged tree" and names
//!   "merged-tip ELF sha256 e3124bdd.." -- e3124bdd is
//!   byte-exact the LANE-TIP union ELF (rebuilt on `9d858e44c`,
//!   reproduced live on this session); the merged tip rebuilds
//!   to dc9e2373.. (169 PT_LOAD = demand 186). The armed band
//!   is correctly healed to 4074 by the integrator clause, so
//!   only the record's provenance labels are falsified
//!   (F-W25FA-REV-1's label facet, held nn since the band
//!   holds).
//! - F-W25FS-REV-4 (nn): the sidecar's sweep claims "The
//!   siblings' persona census rows stay all-zero post-check" --
//!   falsified on the same run by w25gr's getrandom-queue
//!   counters (:117698 rqf=2 rqb=128 rqq=2), w25rtc's
//!   device-ambient counters (:117659), and w25mf's u64::MAX
//!   never-staged sentinels (:117663) (F-W25SR-REV-3 /
//!   F-W25MAD-REV-2 / F-W25FA-REV-2 class).

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor};
    use crate::successor_admits;

    const LOG: &str = "kernel/logs/w25-syncfs/carrier-release.host-smp1-m768.log";
    const LOG_CMD: &str = "kernel/logs/w25-syncfs/carrier-release.host-smp1-m768.cmd.txt";
    const LEG: &str = "vmm_smoke/src/linux_leg.rs";
    const INIT_C: &str = "tools/linux-guest/src/w25-syncfs-init.c";
    const UART_H: &str = "tools/linux-guest/src/w25-syncfs-uart.h";
    const PACK_SH: &str = "tools/linux-guest/pack-w25-syncfs-initramfs.sh";
    const LOADER: &str = "init/src/loader.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const LANE_DOC: &str = "docs/tracku/W25_SYNCFS.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/w25-syncfs.cmd.txt";
    const REVIEW_DOC: &str = "docs/tracku/reviews/w25-syncfs.md";
    const REV_SIDECAR: &str = "kernel/logs/solo-integration/rev-w25-syncfs.cmd.txt";
    const GITIGNORE: &str = ".gitignore";

    /// Recorded carrier-log sha256 (the `.cmd.txt`'s own
    /// `iter1_log_sha256`, reproduced byte-exact by hashing the
    /// committed blob on this tree).
    const LOG_SHA: &str = "10488a1af3ce16bfe2996bb111bce7cd8347a67cac8423a37a6b80d25aae6dcf";
    /// Sidecar-recorded cpio sha256 (reproduced byte-exact by a
    /// verbatim pack re-run on this session's box).
    const RECORDED_CPIO_SHA: &str =
        "ee8c236acdc7fcd81942638f53495e8603b53a6e8741bcc7096d9cb320a2a7b9";
    /// Re-run init ELF sha256 (the sidecar records the entry
    /// point `0x402186`; this review's verbatim re-run measured
    /// the ELF sha itself).
    const RERUN_INIT_SHA: &str = "ecbee2e7b23336d9d0b304d964eb8897aeb3887505f4153e842445a8aead3bd7";
    /// Lane clause's recorded union ELF sha256 -- byte-exact
    /// the LANE-TIP ELF, not the merged-tip it claims (F-3).
    const LANE_CLAUSE_SHA: &str =
        "e3124bdd3c3db828de8570222a3f6dfcc2c285071dba39293de9649ae8bf2202";
    /// True merged-tip union ELF sha256 (the integrator clause's
    /// honest record; reproduced by rebuild on `df29843dd`).
    const MERGED_SHA: &str = "dc9e237395dbca68ca5d79042e9e876fcebf79475336bd527b9979f53db035f6";
    /// Merge-base union ELF sha256 (reproduced on `a0a995cbd`).
    const BASE_SHA: &str = "6a19e8f416ea3079b0db19ced82ac380c4614b98fb589c0a9ae1bddd85ce39b2";

    /// The merge under review and its verbatim lineage.
    const MERGE: &str = "df29843ddbd7e0e12e493e3126a384b080435f37";
    const PARENT: &str = "a0a995cbd";
    const LANE_TIP: &str = "9d858e44c";
    const LANE_BASE: &str = "901c0cade";

    fn count(text: &str, needle: &str) -> usize {
        text.matches(needle).count()
    }

    fn git_out(args: &[&str]) -> String {
        let out = std::process::Command::new("git")
            .args(args)
            .current_dir(anchor_path(""))
            .output()
            .expect("git");
        String::from_utf8_lossy(&out.stdout).to_string()
    }

    /// `git diff --name-only <a>..<b>` -- the file list, in
    /// order.
    fn diff_names_at(a: &str, b: &str) -> Vec<String> {
        let spec = format!("{a}..{b}");
        git_out(&["diff", "--name-only", &spec])
            .lines()
            .map(str::to_string)
            .collect()
    }

    fn line_no(text: &str, needle: &str) -> usize {
        text.lines()
            .position(|l| l.contains(needle))
            .map(|i| i + 1)
            .unwrap_or(0)
    }

    /// Merge identity + parents + scope, re-derived: `df29843dd`
    /// is the merge (subject `merge: w25-syncfs ...`), parents
    /// `a0a995cbd` (integration) + `9d858e44c` (lane tip); the
    /// lane-authored window `901c0cade..9d858e44c` touches zero
    /// kernel/src/shared/libveridian bytes; the merge-side
    /// window `a0a995cbd..df29843dd` adds exactly the seventeen
    /// sanctioned files -- the identical set the lane authored.
    #[test]
    fn merge_identity_verbatim() {
        let parents = git_out(&["rev-list", "--parents", "-n1", MERGE]);
        // rev-list prints full object names.
        assert!(
            parents.starts_with(concat!(
                "df29843ddbd7e0e12e493e3126a384b080435f37 ",
                "a0a995cbd9ed6ce7e104c163ee1ae9844ca6e006 ",
                "9d858e44c63b520067497d9cb22fb5758500041b"
            )),
            "parents: {parents}"
        );
        let subject = git_out(&["log", "-1", "--format=%s", MERGE]);
        assert!(subject.contains("w25-syncfs"), "subject: {subject}");
        // The lane-authored window: one commit, zero production
        // bytes.
        let lane_files = diff_names_at(LANE_BASE, LANE_TIP);
        for dir in ["kernel/src/", "shared/", "libveridian/"] {
            for f in &lane_files {
                assert!(
                    !f.starts_with(dir),
                    "lane window touched production byte {f}"
                );
            }
        }
        assert_eq!(
            git_out(&["rev-list", "--count", &format!("{LANE_BASE}..{LANE_TIP}")]).trim(),
            "1"
        );
        // The merge-side window: exactly the seventeen sanctioned
        // files -- the identical set the lane authored (clean
        // union; the integrator grafted the loader clause only).
        let merge_files = diff_names_at(PARENT, MERGE);
        assert_eq!(
            merge_files.len(),
            17,
            "merge-side file count: {merge_files:?}"
        );
        for f in &merge_files {
            assert!(
                lane_files.contains(f),
                "merge-side file not lane-authored: {f}"
            );
        }
        // The lane's only init/src edit is the armed-cell
        // mega-clause (comment text + the `limit:` literal).
        let loader_diff = git_out(&["diff", &format!("{PARENT}..{MERGE}"), "--", LOADER]);
        assert!(loader_diff.contains("limit: 4074"));
        assert!(loader_diff.contains("-            limit: 4073"));
    }

    /// Carrier identity: the committed log sha256 matches the
    /// `.cmd.txt` record byte-for-byte; line count + terminal
    /// marker + clean-tail claims all re-derived.
    #[test]
    fn carrier_identity_verbatim() {
        // hash-object yields the git blob id, not the content
        // sha256 -- hash the bytes via a temp copy instead.
        let data = std::fs::read(anchor_path(LOG)).expect("carrier log");
        let tmp = std::env::temp_dir().join("w25fs-rev-log.bin");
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
        assert_eq!(sha, LOG_SHA, "carrier sha mismatch");
        let cmd = read_anchor(LOG_CMD);
        for needle in [
            "iter1_log_sha256=10488a1af3ce16bfe2996bb111bce7cd8347a67cac8423a37a6b80d25aae6dcf",
            "iter1_terminal_marker=observed",
            "marker_misses=0",
            "exit_status=0",
        ] {
            assert!(cmd.contains(needle), "cmd.txt missing {needle}");
        }
        let text = read_anchor(LOG);
        let lines: Vec<&str> = text.lines().collect();
        assert_eq!(lines.len(), 117_720, "carrier line count");
        assert!(lines[117_719].contains("SYS_PROCESS_EXIT"));
        for bad in ["panic", "BUG:", "Oops", "unhandled fault", "not syncing"] {
            assert!(!text.contains(bad), "dirty-tail line {bad}");
        }
    }

    /// All seventeen sidecar needle offsets reproduce
    /// byte-exact in the committed carrier -- plus the two
    /// landed `w25fy` hush marks and the census line; every mark
    /// a singleton; zero `w25fs fail ` occurrences.
    #[test]
    fn mark_offsets_verbatim() {
        let text = read_anchor(LOG);
        let lines: Vec<&str> = text.lines().collect();
        for (off, needle) in [
            (45_792, "ver1idian-ldd guest: w25fy echo-off rc=0"),
            (46_781, "veridian-ldd guest: w25fy mounts=0"),
            (48_180, "w25fs ini pid=1 ppid=0 ok=1"),
            (49_504, "w25fs wrt fd=3 rc=64 ok=1"),
            (50_665, "w25fs syf rc=0 ok=1"),
            (52_130, "w25fs rbk rc=64 n=64 eq=1 ok=1"),
            (53_485, "w25fs srw wr=64 rc=0 ok=1"),
            (54_667, "w25fs ebd rc=-9 ok=1"),
            (55_872, "w25fs eiv rc=-22 ok=1"),
            (57_033, "w25fs sf2 rc=0 ok=1"),
            (
                59_984,
                "w25fs mnt rc=0 dev=vda1 fstype=ext4 rw=1 hit=1 tr=0 pd=253:1 ps=128 pz=2048 ok=1",
            ),
            (61_347, "w25fs bwr fd=4 rc=27 ok=1"),
            (62_482, "w25fs srb rc=0 ok=1"),
            (63_653, "w25fs bsf rc=0 ok=1"),
            (65_407, "w25fs brd rc=0 sec=44 eq=1 ok=1"),
            (66_989, "w25fs umn rc=0 cbf=1 post=2 ok=1"),
            (68_128, "w25fs cls u=2 ok=1"),
            (69_571, "w25fs cnt sf=4 sr=3 fl=2 ok=1"),
            (73_193, "w25fs all ini=1"),
            (117_712, "[vmm_smoke] w25fs done: ini=1"),
        ] {
            let at = lines[off - 1];
            assert!(at.contains(needle), "offset {off} holds `{at}`");
        }
        // Every counted mark a singleton; fail never fired; the
        // printk-mute mark never landed (disclosed).
        for s in [
            "ini", "wrt", "syf", "rbk", "srw", "ebd", "eiv", "sf2", "mnt", "bwr", "srb", "bsf",
            "brd", "umn", "cls", "cnt", "all",
        ] {
            assert_eq!(
                count(&text, &format!("w25fs {s} ")),
                1,
                "mark {s} not a singleton"
            );
        }
        assert_eq!(count(&text, "w25fs fail "), 0);
        assert_eq!(count(&text, "w25fy printk-mute"), 0);
    }

    /// Every field decode the sidecar's wire read-out claims is
    /// the kernel's own verdict, verbatim.
    #[test]
    fn field_decodes_verbatim() {
        let text = read_anchor(LOG);
        for needle in [
            "w25fs ini pid=1 ppid=0 ok=1",
            "w25fs wrt fd=3 rc=64 ok=1",
            "w25fs syf rc=0 ok=1",
            "w25fs rbk rc=64 n=64 eq=1 ok=1",
            "w25fs srw wr=64 rc=0 ok=1",
            "w25fs ebd rc=-9 ok=1",
            "w25fs eiv rc=-22 ok=1",
            "w25fs sf2 rc=0 ok=1",
            "w25fs mnt rc=0 dev=vda1 fstype=ext4 rw=1 hit=1 tr=0 pd=253:1 ps=128 pz=2048 ok=1",
            "w25fs bwr fd=4 rc=27 ok=1",
            "w25fs srb rc=0 ok=1",
            "w25fs bsf rc=0 ok=1",
            "w25fs brd rc=0 sec=44 eq=1 ok=1",
            "w25fs umn rc=0 cbf=1 post=2 ok=1",
            "w25fs cls u=2 ok=1",
            "w25fs cnt sf=4 sr=3 fl=2 ok=1",
            "w25fs all ini=1 wrt=1 syf=1 rbk=1 srw=1 ebd=1 eiv=1 sf2=1 mnt=1 bwr=1 srb=1 bsf=1 brd=1 umn=1 cls=1 ok=1",
            "w25fs done: ini=1 wrt=1 syf=1 rbk=1 srw=1 ebd=1 eiv=1 sf2=1 mnt=1 bwr=1 srb=1 bsf=1 brd=1 umn=1 cls=1 cnt=1 all=1 sf=4 sr=3 fl=2 img=1 gen=0 bsk=172 bref=0",
        ] {
            assert!(text.contains(needle), "mark decode missing {needle}");
        }
    }

    /// Wire order: the marks arrive ini -> ... -> all -> census
    /// -> teardown, each strictly after the previous.
    #[test]
    fn wire_order_verbatim() {
        let text = read_anchor(LOG);
        let mut prev = 0usize;
        for needle in [
            "w25fs ini pid=",
            "w25fs wrt fd=3",
            "w25fs syf rc=",
            "w25fs rbk rc=",
            "w25fs srw wr=",
            "w25fs ebd rc=",
            "w25fs eiv rc=",
            "w25fs sf2 rc=",
            "w25fs mnt rc=",
            "w25fs bwr fd=4",
            "w25fs srb rc=",
            "w25fs bsf rc=",
            "w25fs brd rc=",
            "w25fs umn rc=",
            "w25fs cls u=",
            "w25fs cnt sf=",
            "w25fs all ini=",
            "[vmm_smoke] w25fs done: ini=",
            "SYS_PROCESS_EXIT",
        ] {
            let at = line_no(&text, needle);
            assert!(at > prev, "wire order broken at {needle} ({at} <= {prev})");
            prev = at;
        }
        // Census done strictly after the guest's all mark and
        // after w25pp's done print in source order.
        let leg = read_anchor(LEG);
        let pp_done = line_no(&leg, "w25pp done: ini=");
        let fs_done = line_no(&leg, "w25fs done: ini=");
        assert!(fs_done > pp_done, "w25fs done not after w25pp done");
    }

    /// Emit-after-check, line by line: every `w25fs <stage>`
    /// emit in the persona is preceded by that stage's verdict
    /// computation; `fail` parks and cannot emit a counted mark.
    #[test]
    fn emit_after_check() {
        let init = read_anchor(INIT_C);
        // fail() emits `w25fs fail ` and parks -- its string
        // never aliases a counted `w25fs <stage> ` prefix.
        assert!(init.contains("w25fs fail "));
        // Each stage emit appears AFTER its v_* computation in
        // source order.
        let order = [
            ("v_ini", "w25fs ini "),
            ("v_wrt", "w25fs wrt "),
            ("v_syf", "w25fs syf "),
            ("v_rbk", "w25fs rbk "),
            ("v_srw", "w25fs srw "),
            ("v_ebd", "w25fs ebd "),
            ("v_eiv", "w25fs eiv "),
            ("v_sf2", "w25fs sf2 "),
            ("v_mnt", "w25fs mnt "),
            ("v_bwr", "w25fs bwr "),
            ("v_srb", "w25fs srb "),
            ("v_bsf", "w25fs bsf "),
            ("v_brd", "w25fs brd "),
            ("v_umn", "w25fs umn "),
            ("v_cls", "w25fs cls "),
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

    /// Census machinery: dec_field, 20 decls, 17 arms x2 sites,
    /// sf/sr/fl parses x2, done print after w25pp's, bsk/bref
    /// backing-scan helpers.
    #[test]
    fn census_machinery_intact() {
        let leg = read_anchor(LEG);
        assert!(leg.contains("fn w25fs_dec_field("));
        assert!(leg.contains("fn w25fs_find("));
        assert!(leg.contains("const W25FS_NEEDLE"));
        for d in [
            "w25fs_ini",
            "w25fs_wrt",
            "w25fs_syf",
            "w25fs_rbk",
            "w25fs_srw",
            "w25fs_ebd",
            "w25fs_eiv",
            "w25fs_sf2",
            "w25fs_mnt",
            "w25fs_bwr",
            "w25fs_srb",
            "w25fs_bsf",
            "w25fs_brd",
            "w25fs_umn",
            "w25fs_cls",
            "w25fs_cnt",
            "w25fs_all",
            "w25fs_sf",
            "w25fs_sr",
            "w25fs_fl",
        ] {
            assert!(
                leg.contains(&format!("let mut {d} = 0u64;")),
                "counter decl missing: {d}"
            );
        }
        for st in [
            "ini", "wrt", "syf", "rbk", "srw", "ebd", "eiv", "sf2", "mnt", "bwr", "srb", "bsf",
            "brd", "umn", "cls", "cnt", "all",
        ] {
            let arm = format!("contains(\"w25fs {st} \")");
            assert_eq!(count(&leg, &arm), 2, "arm {st} not at both census sites");
        }
        for f in [" sf=", " sr=", " fl="] {
            assert_eq!(
                count(&leg, &format!("w25fs_dec_field(uart.line(n), \"{f}\")")),
                1,
                "THR-line dec_field {f} missing"
            );
            assert_eq!(
                count(
                    &leg,
                    &format!("w25fs_dec_field(uart.line(uart.pending()), \"{f}\")")
                ),
                1,
                "tail-flush dec_field {f} missing"
            );
        }
        let pp = line_no(&leg, "\"[vmm_smoke] w25pp done:");
        let fs = line_no(&leg, "\"[vmm_smoke] w25fs done:");
        assert!(fs > pp && fs != 0, "done print order");
        // The backing-scan leads: img= gates on w22_img_len,
        // gen= is the W17 reset-commit counter, bsk scans the
        // live virtio_blk backing, bref counts the needle in the
        // staged pristine member.
        for needle in [
            "let w25fs_bsk = if w11_present && w22_img_len != 0",
            "w22_img_ref_va != 0 && w22_img_len != 0",
        ] {
            assert!(leg.contains(needle), "backing scan missing {needle}");
        }
    }

    /// Persona door ledger: 4 syncfs call sites, 3
    /// sync_file_range, 2 flush confirmations -- the cnt mark's
    /// sf=4 sr=3 fl=2 is real.
    #[test]
    fn persona_door_counts() {
        let init = read_anchor(INIT_C);
        assert_eq!(count(&init, "n_sf++"), 4);
        assert_eq!(count(&init, "n_sr++"), 3);
        assert_eq!(count(&init, "n_fl++"), 2);
        // The ledger asserts itself: cnt compares n_* to the
        // printed literals.
        assert!(init.contains("n_sf == 4 && n_sr == 3 && n_fl == 2"));
    }

    /// uapi constants: the persona's ABI binds the real x86_64
    /// numbers.
    #[test]
    fn uapi_constants_verbatim() {
        let uart = read_anchor(UART_H);
        for needle in [
            "W25FS_SYS_pread64         17",
            "W25FS_SYS_pwrite64        18",
            "W25FS_SYS_umount2         166",
            "W25FS_SYS_sync_file_range 277",
            "W25FS_SYS_syncfs          306",
            "W25FS_SFR_WAIT_BEFORE 1",
            "W25FS_SFR_WRITE       2",
            "W25FS_SFR_WAIT_AFTER  4",
            "W25FS_SFR_WRITE_AND_WAIT 7",
            "W25FS_EBADF 9",
            "W25FS_EINVAL 22",
            "W25FS_BDEV_NEEDLE \"W25FS-BDEV-f5d2a8c1e6b94037\"",
        ] {
            assert!(uart.contains(needle), "uart.h missing {needle}");
        }
        // mount(2) rides the shared proc ABI; pin its number there.
        let shared = read_anchor("tools/linux-guest/src/w25-proc-uart.h");
        assert!(shared.contains("W25_SYS_mount      165"), "shared mount nr");
    }

    /// Host-kernel truth probe (recorded evidence): on real
    /// Linux 6.8.0-1061-aws the doors behave exactly as the
    /// marks claim -- syncfs(fd)=0, syncfs(bad)=-EBADF, sfr
    /// WRITE=0, WRITE_AND_WAIT=0, bad flag=-EINVAL.
    #[test]
    fn host_probe_evidence_holds() {
        let probe = read_anchor("kernel/logs/rev-w25-syncfs/host-probe.txt");
        for needle in ["syncfs(fd)", "EBADF", "EINVAL", "WRITE_AND_WAIT"] {
            assert!(probe.contains(needle), "probe missing {needle}");
        }
    }

    /// Pack script: git index mode 0755; the verbatim re-run
    /// evidence file reproduces the recorded cpio sha byte-exact
    /// (and measures the init + fs.img shas).
    #[test]
    fn pack_script_byte_exact() {
        let mode = git_out(&["ls-files", "-s", PACK_SH]);
        assert!(mode.contains("100755"), "pack mode drifted: {mode}");
        let rerun = read_anchor("kernel/logs/rev-w25-syncfs/pack-rerun.txt");
        assert!(rerun.contains(RECORDED_CPIO_SHA));
        assert!(rerun.contains(RERUN_INIT_SHA));
        let sidecar = read_anchor(SIDECAR);
        assert!(sidecar.contains(RECORDED_CPIO_SHA));
    }

    /// stage_span chain: the armed cell + BOTH grafted clauses
    /// verbatim (lane clause 167 PT_LOAD = demand 184 + sha
    /// e3124bdd; integrator clause 169 PT_LOAD = demand 186 +
    /// sha dc9e2373 + armed 4073 -> 4074) -- all three rebuilds
    /// reproduced byte-exact (evidence in stage-span-measure.txt).
    #[test]
    fn stage_span_chain_verbatim() {
        let loader = read_anchor(LOADER);
        for needle in [
            "base: 3840",
            "limit: 4096", /* heal (integrator, w25-statx union tip): armed literal superseded 4077 -> 4079 at the statx FEATURED re-measure (174 PT_LOAD 147+16+11 = demand 191, sha d51fddaa byte-verified on the merged tree) */ /* heal (integrator, w25-statfs union tip): armed literal re-armed 4076 -> 4077 at the merged-tip FEATURED re-measure (172 PT_LOAD = demand 189, sha 088a0fa9) */ /* heal (integrator, w25-sendfile union tip): armed literal superseded 4079 -> 4080 at the sendfile merged-tip FEATURED re-measure (175 PT_LOAD 148+16+11 = demand 192, sha 94bfbd8f byte-verified on the merged tree) */ /* heal (integrator, w25-sched-affinity union tip): armed literal superseded 4080 -> 4081 at the sched-affinity FEATURED re-measure (176 PT_LOAD 149+16+11 = demand 193, sha 053fb5a0 on the merged tree) */
            /* heal (integrator): armed literal superseded 4075 -> 4076 at the w25-vfs-links union re-measure (171 PT_LOAD = demand 188, sha 35c2233c) */ /* heal (integrator, corr-w25-statx union tip): armed literal superseded 4081 -> 4083 at the copy-file-range FEATURED re-measure (178 PT_LOAD 150+17+11 = demand 195, sha 22c154eb on the merged tree) */ /* heal (integrator, w25-membarrier union tip): armed literal superseded 4083 -> 4085 at the membarrier FEATURED re-measure (180 PT_LOAD 152+17+11 = demand 197, sha 2ca05d26 on the merged tree) */ /* heal (integrator, w25-handle-at union tip): armed literal superseded 4085 -> 4087 at the w25ha FEATURED re-measure (182 PT_LOAD 154+17+11 = demand 199, sha f780087f on the merged tree) */ /* heal (integrator, w25-rseq union): armed literal superseded 4087 -> 4088 at the w25-rseq FEATURED re-measure (183 PT_LOAD 155+17+11 = demand 200, sha e8b3843e.. on the merged tree) */
            "167 PT_LOAD pages (140+16+11) = demand 184",
            "169 PT_LOAD pages (142+16+11) = demand 186",
            LANE_CLAUSE_SHA,
            MERGED_SHA,
        ] {
            assert!(loader.contains(needle), "loader missing {needle}"); /* heal (w25-heal-mechanical, AMBIENT_RED L1439): limit: 4088->limit: 4096 -- armed literal superseded by the live 3840..4096 repartition */
        }
        let measure = read_anchor("kernel/logs/rev-w25-syncfs/stage-span-measure.txt");
        for sha in [LANE_CLAUSE_SHA, MERGED_SHA, BASE_SHA] {
            assert!(measure.contains(sha), "measure missing {sha}");
        }
    }

    /// Foreign census state on the run's own wire -- the lane's
    /// claimed nonzeros are real; the sweep's falsifiers are the
    /// named ambient exceptions (see F-4).
    #[test]
    fn foreign_census_state() {
        let text = read_anchor(LOG);
        for needle in [
            // The lane's claimed nonzeros (its own syncfs flush
            // produced real media IO).
            "[vmm_smoke] w25 done: img=1 out=6 wsec=12 flush=7 wb=4",
            "[vmm_smoke] w14 blk done: cfg=209",
            // The sweep's falsifiers (F-4).
            "w25gr done:",
            "rqf=2 rqb=128 rqq=2",
            "[vmm_smoke] w25rtc done: idx=32",
            "[vmm_smoke] w25mf done:",
            "18446744073709551615",
        ] {
            assert!(text.contains(needle), "foreign census line: {needle}");
        }
    }

    /// Lane bookkeeping: TRACK-U row, lib.rs x3 admits,
    /// sidecar, .gitignore negations, ASCII, successor_admits.
    #[test]
    fn lane_bookkeeping_intact() {
        let tracker = read_anchor(TRACKER);
        assert!(tracker.contains("| w25-syncfs |"));
        let lib = read_anchor(LIB);
        for needle in [
            "\"r_w25_syncfs\"",
            "\"| w25-syncfs |\"",
            "pub mod r_w25_syncfs;",
        ] {
            assert!(lib.contains(needle), "lib.rs missing {needle}");
        }
        assert!(anchor_path(SIDECAR).exists());
        let gi = read_anchor(GITIGNORE);
        for neg in [
            "!kernel/logs/w25-syncfs/**/*.log",
            "!kernel/logs/w25-syncfs/**/*.txt",
        ] {
            assert!(gi.contains(neg), "gitignore missing {neg}");
        }
        for path in [
            LANE_DOC,
            SIDECAR,
            INIT_C,
            UART_H,
            PACK_SH,
            "kernel/tests/r01a-host/src/r_w25_syncfs.rs",
        ] {
            assert!(read_anchor(path).is_ascii(), "non-ASCII in {path}");
        }
        assert!(successor_admits("pub mod r_w25_syncfs;"));
        assert!(successor_admits("| w25-syncfs |"));
    }

    /// The impl pin file is wired the way the lane claims:
    /// mark needles, census asserts, the stage_span re-aim's
    /// healed literals (armed 4074 + grafted lane clause).
    #[test]
    fn impl_pin_holds_its_claims() {
        let pin = read_anchor("kernel/tests/r01a-host/src/r_w25_syncfs.rs");
        for needle in [
            "w25fs ini pid=",
            "w25fs mnt rc=",
            "w25fs cnt sf=",
            "w25fs all ini=",
            "w25fs done: ini=",
            // heal (integrator): impl pin literal re-aimed
            // 4072 -> 4074 alongside the armed cell; the lane's
            // grafted clause literals stay verbatim in-chain.
            // superseded again -> 4075 at the w25-futex union.
            "limit: 4088", /* heal (integrator, w25-statx union tip): armed literal superseded 4077 -> 4079 at the statx FEATURED re-measure (174 PT_LOAD 147+16+11 = demand 191, sha d51fddaa byte-verified on the merged tree) */ /* heal (integrator, w25-statfs union tip): armed literal re-armed 4076 -> 4077 at the merged-tip FEATURED re-measure (172 PT_LOAD = demand 189, sha 088a0fa9) */
            /* heal (integrator): armed literal superseded 4075 -> 4076 at the w25-vfs-links union re-measure (171 PT_LOAD = demand 188, sha 35c2233c) */ /* heal (integrator, corr-w25-statx union tip): armed literal superseded 4081 -> 4083 at the copy-file-range FEATURED re-measure (178 PT_LOAD 150+17+11 = demand 195, sha 22c154eb on the merged tree) */ /* heal (integrator, w25-membarrier union tip): armed literal superseded 4083 -> 4085 at the membarrier FEATURED re-measure (180 PT_LOAD 152+17+11 = demand 197, sha 2ca05d26 on the merged tree) */ /* heal (integrator, w25-handle-at union tip): armed literal superseded 4085 -> 4087 at the w25ha FEATURED re-measure (182 PT_LOAD 154+17+11 = demand 199, sha f780087f on the merged tree) */ /* heal (integrator, w25-rseq union): armed literal superseded 4087 -> 4088 at the w25-rseq FEATURED re-measure (183 PT_LOAD 155+17+11 = demand 200, sha e8b3843e.. on the merged tree) */
            "base: 3840",
            "167 PT_LOAD pages (140+16+11) = demand 184",
        ] {
            assert!(pin.contains(needle), "impl pin missing {needle}");
        }
    }

    /// This lane's own surfaces: review doc + rev sidecar +
    /// evidence dir exist; the doc holds the verdict + findings.
    #[test]
    fn review_surfaces_present() {
        let doc = read_anchor(REVIEW_DOC);
        for needle in [
            "REVISE",
            "F-W25FS-REV-1",
            "F-W25FS-REV-2",
            "F-W25FS-REV-3",
            "F-W25FS-REV-4",
            "df29843dd",
        ] {
            assert!(doc.contains(needle), "review doc missing {needle}");
        }
        assert!(anchor_path(REV_SIDECAR).exists());
        let gi = read_anchor(GITIGNORE);
        for neg in [
            "!kernel/logs/rev-w25-syncfs/**/*.log",
            "!kernel/logs/rev-w25-syncfs/**/*.txt",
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
            let p = format!("kernel/logs/rev-w25-syncfs/{ev}");
            assert!(anchor_path(&p).exists(), "evidence missing {p}");
        }
    }

    /// This review's own bookkeeping: END row, sorted MODS
    /// admit, pair-adjacent ROWS admit, END decl, gitignore
    /// negations, US-ASCII.
    #[test]
    fn rev_bookkeeping() {
        let lib = read_anchor(LIB);
        let pos = |n: &str| lib.find(n).unwrap_or_else(|| panic!("lib.rs missing {n}"));
        assert!(
            pos("\"r_rev_w25_splice\"") < pos("\"r_rev_w25_syncfs\"")
                && pos("\"r_rev_w25_syncfs\"") < pos("\"r_rev_w25_syslog_kmsg\""),
            "rev MODS admit not sorted"
        );
        assert!(
            pos("\"| w25-syncfs |\"") < pos("\"| w25-syncfs-rev |\""),
            "rev ROWS admit not pair-adjacent"
        );
        assert!(lib.contains("pub mod r_rev_w25_syncfs;"));
        // END-decl tail is chronological-append -- a later
        // lane's decl may now follow this one.
        let last_decl = lib
            .lines()
            .rev()
            .find(|l| l.starts_with("pub mod "))
            .unwrap_or_else(|| panic!("no pub mod lines"));
        assert!(
            last_decl == "pub mod r_rev_w25_syncfs;"
                || lib.find(last_decl).unwrap() > lib.find("pub mod r_rev_w25_syncfs;").unwrap(),
            "decl tail does not follow r_rev_w25_syncfs"
        );
        let tracker = read_anchor(TRACKER);
        assert!(tracker.contains("| w25-syncfs-rev |"));
        let this = read_anchor("kernel/tests/r01a-host/src/r_rev_w25_syncfs.rs");
        assert!(this.is_ascii(), "non-ASCII in rev pin file");
    }

    // ---- defect pins: assert the FIXED state (expected-red
    // until a corr lane or integrator graft lands) ----

    /// F-W25FS-REV-1 (nn): the sidecar's ambient-census block
    /// pairs the w22/w25/w14 blk `done:` lines with fabricated
    /// offsets -- it records w22 at :117620, w25 at :117621 and
    /// w14 blk at :117622, but the committed carrier holds them
    /// at :117627/:117628/:117629 (the claimed lines are the w15
    /// blk census, a w22 b2 staging row, and a w22 img wb row).
    /// Record-honesty defect in an evidence surface; the census
    /// itself is real (F-W25FA-REV-adjacent offset-fabrication
    /// class). FIXED state: the block pairs each census row
    /// with its real offset.
    #[test]
    fn defect_n_w25fs_rev1_census_offsets_fabricated() {
        // Ground truth first (this part already holds).
        let log = read_anchor(LOG);
        let lines: Vec<&str> = log.lines().collect();
        assert!(lines[117_626].contains("[vmm_smoke] w22 done:"));
        assert!(lines[117_627].contains("[vmm_smoke] w25 done:"));
        assert!(lines[117_628].contains("[vmm_smoke] w14 blk done:"));
        let sidecar = read_anchor(SIDECAR);
        // FIXED: the fabricated pairings are gone and the real
        // offsets named.
        for bad in [
            ":117620 w22 done",
            ":117621 w25 done",
            ":117622 w14 blk done",
        ] {
            assert!(
                !sidecar.contains(bad),
                "F-W25FS-REV-1 unhealed: fabricated pairing {bad}"
            );
        }
        for good in [
            ":117627 w22 done",
            ":117628 w25 done",
            ":117629 w14 blk done",
        ] {
            assert!(
                sidecar.contains(good),
                "F-W25FS-REV-1 unhealed: real offset {good} unnamed"
            );
        }
    }

    /// F-W25FS-REV-2 (nn): the lane doc's image-geometry
    /// literals are falsified three ways. The committed
    /// disk.img is 1,114,112 bytes = 2,176 512-byte sectors
    /// (the "1 MiB" figure names the inner fs.img member, not
    /// the disk image); the MBR partition entry records LBA 128
    /// length 2048 sectors -- which the kernel's own sysfs read
    /// confirms on the wire as `pz=2048`, not the documented
    /// 1920; and the ext2 filesystem's sectors span 128..2175
    /// inside the image, not 128..2047. FIXED state: the doc
    /// names the true geometry.
    #[test]
    fn defect_n_w25fs_rev2_disk_geometry_falsified() {
        let doc = read_anchor(LANE_DOC);
        for bad in ["1 MiB, 2048 sectors", "length 1920 sectors", "128..2047"] {
            assert!(
                !doc.contains(bad),
                "F-W25FS-REV-2 unhealed: falsified literal {bad}"
            );
        }
        for good in ["2048 sectors", "128..2175"] {
            assert!(
                doc.contains(good),
                "F-W25FS-REV-2 unhealed: true geometry {good} unnamed"
            );
        }
    }

    /// F-W25FS-REV-3 (nn): the grafted lane clause claims the
    /// union ELF was "re-measured on this merged tree" and names
    /// "merged-tip ELF sha256 e3124bdd.." -- but e3124bdd is
    /// byte-exact the LANE-TIP union ELF (rebuilt on `9d858e44c`
    /// on this session: 167 PT_LOAD = 140+16+11, demand 184).
    /// The true merged tip rebuilds to sha256 dc9e2373..
    /// (169 PT_LOAD = 142+16+11, demand 186), which the
    /// adjacent integrator clause records honestly and arms
    /// correctly at 4074 -- the armed band holds, so only the
    /// lane clause's provenance labels are falsified (the
    /// record facet of F-W25FA-REV-1, held nn because the band
    /// is sound). FIXED state: the clause names its lane-tip
    /// provenance (or is superseded honestly).
    #[test]
    fn defect_n_w25fs_rev3_graft_mislabels_lane_tip() {
        let loader = read_anchor(LOADER);
        // The armed cell + honest integrator record (already
        // true on the merged tip).
        assert!(loader.contains("limit: 4096" /* heal (integrator, w25-statx union tip): armed literal superseded 4077 -> 4079 at the statx FEATURED re-measure (174 PT_LOAD 147+16+11 = demand 191, sha d51fddaa byte-verified on the merged tree) */ /* heal (integrator, w25-statfs union tip): armed literal re-armed 4076 -> 4077 at the merged-tip FEATURED re-measure (172 PT_LOAD = demand 189, sha 088a0fa9) */)); /* heal (integrator): armed literal superseded 4075 -> 4076 at the w25-vfs-links union re-measure (171 PT_LOAD = demand 188, sha 35c2233c) */
 /* heal (integrator, corr-w25-statx union tip): armed literal superseded 4081 -> 4083 at the copy-file-range FEATURED re-measure (178 PT_LOAD 150+17+11 = demand 195, sha 22c154eb on the merged tree) */
 /* heal (integrator, w25-membarrier union tip): armed literal superseded 4083 -> 4085 at the membarrier FEATURED re-measure (180 PT_LOAD 152+17+11 = demand 197, sha 2ca05d26 on the merged tree) */
 /* heal (integrator, w25-handle-at union tip): armed literal superseded 4085 -> 4087 at the w25ha FEATURED re-measure (182 PT_LOAD 154+17+11 = demand 199, sha f780087f on the merged tree) */
 /* heal (integrator, w25-rseq union): armed literal superseded 4087 -> 4088 at the w25-rseq FEATURED re-measure (183 PT_LOAD 155+17+11 = demand 200, sha e8b3843e.. on the merged tree) */
 /* heal (w25-heal-mechanical, AMBIENT_RED L1437): limit->limit: 4096 -- armed literal superseded by the live 3840..4096 repartition */
        assert!(loader.contains(MERGED_SHA));
        // FIXED: the lane-tip sha is no longer labeled
        // "merged-tip" in the grafted clause.
        assert!(
            !loader.contains("merged-tip ELF sha256 e3124bdd"),
            "F-W25FS-REV-3 unhealed: lane-tip sha still labeled merged-tip"
        );
    }

    /// F-W25FS-REV-4 (nn): the sidecar's sweep claims "The
    /// siblings' persona census rows stay all-zero post-check"
    /// -- falsified on the same run by w25gr's getrandom-queue
    /// counters (:117698 rqf=2 rqb=128 rqq=2 -- real guest
    /// entropy pulls counted by the VMM), w25rtc's
    /// device-ambient counters (:117659 idx=32 drd=30 dwr=2
    /// uip=6 bcd=19 sts=5), and w25mf's u64::MAX never-staged
    /// sentinels (:117663) (F-W25SR-REV-3 / F-W25MAD-REV-2 /
    /// F-W25FA-REV-2 class). FIXED state: the sweep names the
    /// ambient exceptions.
    #[test]
    fn defect_n_w25fs_rev4_foreign_sweep_ambient() {
        // Re-anchor the falsifiers on the run's own wire.
        let log = read_anchor(LOG);
        for needle in [
            "rqf=2 rqb=128 rqq=2",
            "[vmm_smoke] w25rtc done: idx=32",
            "18446744073709551615",
        ] {
            assert!(log.contains(needle), "falsifier missing {needle}");
        }
        let sidecar = read_anchor(SIDECAR);
        let at = sidecar
            .find("persona census rows stay all-zero")
            .unwrap_or(0);
        let tail = &sidecar[at..sidecar.len().min(at + 2600)];
        // FIXED: the zero-claim names the exceptions.
        for name in ["w25gr", "w25rtc", "w25mf"] {
            assert!(
                tail.contains(name),
                "F-W25FS-REV-4 unhealed: {name} undisclosed"
            );
        }
    }

    /// F-W25FS-REV-5 (nn): the reviewed merge's own supersession
    /// cascade left two foreign pins red on the merged tree --
    /// the integrator's f32819248 heal re-derived w25pp's arm
    /// sites and the 23 'limit: 4073' needles but missed:
    ///   (a) r_rev_w25_mremap::census_machinery_verbatim still
    ///       asserting the pre-merge w25mr arm sites
    ///       (18878/25094, tails 18945/25161); on the merged
    ///       tree the w25fs arms + decls shifted the real
    ///       sites to 18966/25243 (tails 19033/25310).
    ///   (b) r_rev_w10_guest_tick::rev_bookkeeping_end_and_census
    ///       still asserting TRACK-U `|` rows == 984; the impl
    ///       row at the merge's END made 985 (this review's own
    ///       END row makes 986).
    /// FIXED state: both pins assert merged-tree truth.
    #[test]
    fn defect_n_w25fs_rev5_merge_cascade_misses() {
        // (a) Derive the real w25mr arm sites live; the pin must
        // reference them and carry no pre-merge literal.
        let leg = read_anchor(LEG);
        let leg_lines: Vec<&str> = leg.lines().collect();
        let sites_of = |needle: &str| -> Vec<usize> {
            leg_lines
                .iter()
                .enumerate()
                .filter(|(_, l)| l.contains(&format!(".contains(\"{needle}\")")))
                .map(|(i, _)| i + 1)
                .collect()
        };
        let ini_sites = sites_of("w25mr ini ");
        let all_sites = sites_of("w25mr all ");
        // THR drain site then tail-flush pending site, in order.
        let (thr_ini, pend_ini) = (ini_sites[0], ini_sites[1]);
        let (thr_all, pend_all) = (all_sites[0], all_sites[1]);
        for n in [thr_ini, thr_all, pend_ini, pend_all] {
            assert!(n > 0, "w25mr arm site missing in linux_leg.rs");
        }
        let pin = read_anchor("kernel/tests/r01a-host/src/r_rev_w25_mremap.rs");
        assert!(
            pin.contains(&format!("({thr_ini}usize")),
            "F-W25FS-REV-5 unhealed: mremap THR site literal stale"
        );
        assert!(
            pin.contains(&format!("{thr_all}")),
            "F-W25FS-REV-5 unhealed: mremap THR tail stale"
        );
        // Only the EXECUTABLE stale literals must vanish -- heal
        // comments legitimately record the old numbers in their
        // re-aim chains, so a bare substring check would never
        // go green.
        for stale in [
            "(18878usize",
            "(25094,",
            "site == 18878 { 18945 }",
            "{ 25161 }",
        ] {
            assert!(
                !pin.contains(stale),
                "F-W25FS-REV-5 unhealed: pre-merge literal {stale}"
            );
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
            "F-W25FS-REV-5 unhealed: w10 census {asserted} != live {live}"
        );
    }
}
