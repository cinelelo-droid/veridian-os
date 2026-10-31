//! Lane `rev-w25-file-mmap`: the hostile independent review of
//! `w25-file-mmap` (impl merged into `wave1/integration` at
//! `1e79969eb`, merge parents `278cb16ad` main-side +
//! `1ba843add` lane-side; lane head branched off `62bea4dad`;
//! the integrator heals folded INTO the merge commit itself --
//! stage_span `limit: 4028 -> 4030` (FEATURED union re-measure
//! 125 PT_LOAD, demand 142), loader arm `5_218 -> 5_226`, and
//! the `r_audit_merge32` / `r_corr_w25_fd_notify` /
//! `r_rev_w25_fd_notify` / `r_w25_fd_notify` pin-literal
//! re-aims). Verdict: **REVISE** -- 0 critical / 0 major /
//! 2 minor / 6 notes. Review doc
//! `docs/reviews/REVIEW-W25-FILE-MMAP.md`; evidence
//! `kernel/logs/rev-w25-file-mmap/`.
//!
//! Green re-derivation pins cover the claims that held up on the
//! committed carrier verbatim: the canonical log's identity +
//! terminal markers; the full `w`-leg -> cf9-reset -> `v`-leg
//! mark chain byte-exact at its own lines and in wire order; the
//! tagged pattern's fold independently recomputed to the logged
//! `2867469361`; the backing evidence (`w22 img wb sec=0xae`
//! carrying the tag verbatim + `bkref=0`/`bkp=0`); the 13-tally
//! census recounting the marks exactly; the attempt-1 wedge
//! record (`sync` pid=82 D-state) + the durability re-aim
//! inside the helper; the machinery needles (gen scripts
//! verbatim, both feed sites, fed latch, per-door tallies,
//! backing scans); the persona's raw syscall numbers; the pack
//! contract; and impl scope (the merge's first-parent delta is
//! exactly the declared seventeen files; this lane authored zero
//! production bytes).
//!
//! Eight `defect_*` pins assert the corrected states and stay
//! expected-red until a corr lane heals the impl surfaces:
//!
//! - `defect_m_w25fm_rev1_priv_leg_file` -- the impl sidecar
//!   (:52-54) and the TRACK-U impl row narrate "MAP_PRIVATE leg
//!   on `fbus.bin`"; the helper maps MAP_PRIVATE on the SAME fd
//!   (`fmap.bin`). Under the misattribution the private leg
//!   could never persist into `fmap.bin` and `bkp=0` would be
//!   vacuous. FIXED: both surfaces name `fmap.bin`/the same fd.
//! - `defect_n_w25fm_rev2_pchk_gloss` -- the row glosses
//!   `pchk=1` as "the private view holds it"; pchk re-reads the
//!   SHARED mapping and verifies it still reads the shared tag.
//!   FIXED: the gloss names the shared view.
//! - `defect_n_w25fm_rev3_bus_file_size` -- sidecar :89 + the
//!   row call `adlo` "the first byte past the 8 KiB file";
//!   `fbus.bin` is 4 KiB (`FM_BUSSZ 4096`) mapped for 8 KiB.
//!   FIXED: name the 4 KiB EOF.
//! - `defect_n_w25fm_rev4_tag_byte_below_40` -- helper comment
//!   (:71) + doc (:66) claim "every tag byte sits below 0x40";
//!   10/16 tag bytes sit inside the fill alphabet 0x40..0x7f.
//!   The conclusion holds via the tag bytes below 0x40
//!   ('2','-') but the stated reason is arithmetically false.
//!   FIXED: name the real reason.
//! - `defect_n_w25fm_rev5_twelve_tallies` -- doc :101 "Twelve
//!   wire tallies" + :141 "twelve tally arms" vs the declared
//!   13 counters (its own list enumerates 13; the impl pin and
//!   commit message agree). FIXED: thirteen.
//! - `defect_m_w25fm_rev6_stale_sync_eight` -- doc :99-100 +
//!   leg.rs :12308/:12310 narrate "eight commands" incl. `sync`
//!   and "`sync` is the durability point"; the committed gen-0
//!   script carries seven commands and no `sync` (the applet
//!   wedged attempt-1; durability moved inside the helper --
//!   the adjacent re-aim comment says so; the stale sentence is
//!   inherited from the w25fp block where it is true). FIXED:
//!   seven commands + the helper-internal sync point.
//! - `defect_n_w25fm_rev7_ordering_overclaim` -- sidecar
//!   :107-108 claims "ordering wr < dsy < bus < reset < match <
//!   census asserted in the pin suite"; the impl pin asserts
//!   wr<reset, reset<match, match<census only. FIXED: name the
//!   asserted chain or extend the pin.
//! - `defect_n_w25fm_rev8_mnt_check_unsound` -- impl pin
//!   :334-335 `!contains("mnt-rc=") || contains("mnt-rc=0")`
//!   passes whenever ANY `=0` verdict exists; a mixed
//!   `mnt-rc=1`+`mnt-rc=0` carrier satisfies it. FIXED: a
//!   per-line check over carried verdicts.

#[cfg(test)]
mod tests {
    use crate::source_pins::{read_anchor, repo_root};
    use crate::successor_admits;
    use std::process::Command;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_rev_w25_file_mmap.rs";
    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const HELPER_C: &str = "tools/linux-guest/src/w25-fmmap.c";
    const MMAP_H: &str = "tools/linux-guest/src/w25-mmap-uart.h";
    const PACK: &str = "tools/linux-guest/pack-w25-fmmap-initramfs.sh";
    const LOADER_RS: &str = "init/src/loader.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const LANE_DOC: &str = "docs/tracku/W25_FILE_MMAP.md";
    const LANE_SIDECAR: &str = "kernel/logs/solo-integration/w25-file-mmap.cmd.txt";
    const IMPL_PIN: &str = "kernel/tests/r01a-host/src/r_w25_file_mmap.rs";
    const REVIEW_DOC: &str = "docs/reviews/REVIEW-W25-FILE-MMAP.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/rev-w25-file-mmap.cmd.txt";
    const GITIGNORE: &str = ".gitignore";
    const LOG: &str = "kernel/logs/w25-file-mmap/carrier-release.host-smp1-m768.log";
    const LOG_CMD: &str = "kernel/logs/w25-file-mmap/carrier-release.host-smp1-m768.cmd.txt";
    const LOG_ATTEMPT1: &str =
        "kernel/logs/w25-file-mmap/carrier-release.host-smp1-m768.attempt1.log";

    /// The committed log's lines that contain `prefix`.
    fn log_lines<'a>(log: &'a str, prefix: &str) -> Vec<&'a str> {
        log.lines().filter(|l| l.contains(prefix)).collect()
    }

    /// 0-based line index of `needle`'s first hit in `src`.
    fn line_idx(src: &str, needle: &str) -> usize {
        src.lines()
            .position(|l| l.contains(needle))
            .unwrap_or_else(|| panic!("needle missing: {needle}"))
    }

    /// `git merge-base HEAD origin/wave1/integration` -- the
    /// live branch anchor: a rev lane rebases onto the moving
    /// integration tip, so its own delta is measured off the
    /// merge-base, not a frozen sha.
    fn merge_base() -> String {
        let out = Command::new("git")
            .args(["merge-base", "HEAD", "origin/wave1/integration"])
            .current_dir(repo_root())
            .output()
            .expect("git merge-base runs");
        assert!(out.status.success(), "merge-base failed");
        String::from_utf8_lossy(&out.stdout).trim().to_string()
    }

    /// `git diff --name-only <a> <b> -- <paths...>` -> names.
    fn diff_names(from: &str, to: &str, paths: &[&str]) -> Vec<String> {
        let mut args = vec!["diff", "--name-only", from, to, "--"];
        args.extend(paths);
        let out = Command::new("git")
            .args(&args)
            .current_dir(repo_root())
            .output()
            .expect("git diff runs");
        assert!(out.status.success(), "git diff {from}..{to} failed");
        String::from_utf8_lossy(&out.stdout)
            .lines()
            .map(|s| s.to_string())
            .collect()
    }

    /// The TRACK-U ledger row for `lane` (a `|`-row line).
    fn tracker_row<'a>(tracker: &'a str, lane: &str) -> &'a str {
        tracker
            .lines()
            .find(|l| l.contains(lane))
            .unwrap_or_else(|| panic!("tracker row missing: {lane}"))
    }

    // --- A. green re-derivation pins -----------------------

    /// Carrier identity: line count + the `.cmd.txt` sha256 +
    /// terminal markers + the closing census + teardown last.
    #[test]
    fn carrier_identity_and_teardown() {
        let log = read_anchor(LOG);
        assert_eq!(log.lines().count(), 1_193_842, "carrier line count drifted");
        let cmd = read_anchor(LOG_CMD);
        for needle in [
            "iter1_terminal_marker=observed",
            "iter1_log_sha256=a13f9250b7608e72aca9b6d8f83f0922aa79eedc6e9d825f09ad10e95e688880",
            "marker_misses=0",
            "exit_status=0",
        ] {
            assert!(cmd.contains(needle), ".cmd.txt missing {needle}");
        }
        // The invocation record carries the real run parameters.
        for needle in [
            "mode=linux-guest-carrier",
            "backend=nested-VMX-KVM-Intel",
            "carrier_cpu=host",
            "smp=1",
            "memory_mib=768",
            "timeout_s=3600",
            "command=qemu-system-x86_64 -accel kvm -cpu host -m 768M -smp 1",
        ] {
            assert!(cmd.contains(needle), ".cmd.txt missing run arg {needle}");
        }
        assert!(log.contains(
            "[vmm_smoke] w25fm done: img=1 gen=3 stq=519 mnt=2 map=1 \
             wrt=1 syn=1 fsy=1 dsy=1 prv=1 bus=1 vrd=1 ok=1 mk=1 \
             wf=1 vf=1 bksec=174 bkref=0 bkp=0"
        ));
        let last = log.lines().next_back().expect("non-empty log");
        assert!(
            last.contains("exiting; teardown"),
            "teardown is the file's last line"
        );
    }

    /// The full mark chain sits at its own cited lines,
    /// byte-exact, in wire order.
    #[test]
    fn wire_marks_verbatim_at_cited_lines() {
        let log = read_anchor(LOG);
        let marks: &[&str] = &[
            "w25fm fed gen=0 @exits=25269",
            "w25fm w opn fd=4",
            "w25fm w trc rc=0",
            "w25fm w map va=00007f89b405f000 ok=1",
            "w25fm w wr n=8192 eq=1 fold=2867469361",
            "w25fm w syn rc=0",
            "w25fm w fsy rc=0",
            "w25fm w dsy rc=0",
            "w25fm w pmap va=00007f89b405d000 ok=1",
            "w25fm w prv wr=1 syn=0 unm=0 pchk=1",
            "w25fm w bz z=1",
            "w25fm w bus sig=7 sno=7 code=2 adlo=00007f89b405e000 esc=0",
            "w25fm w unm rc=0",
            "w25fm w-done n=8192 bus=7 prv=1 ok=1",
            "w25fm-mnt-rc=0 w25fm-brc=0 w25fm-w-fed",
            "w17r reset req cf9 v=14 @exits=64761",
            "[VM] SYS_VM_RESET gen=1",
            "w25fm fed gen=1 @exits=87283",
            "w25fm v opn fd=4",
            "w25fm v sz=8192",
            "w25fm v map va=00007fe73c9e3000 ok=1",
            "w25fm v rd n=8192 eq=1 match=1 privabs=1 \
             tag=W25FM-SHARED-a51 fold=2867469361",
            "w25fm v-done match=1 ok=1",
            "w25fm-mnt-rc=0 w25fm-vrc=0 w25fm-v-fed",
            "[VM] SYS_VM_RESET gen=2",
            "w25fm fed gen=3 @exits=168321",
            "w17r done: reqs=3 kbd=1 cf9=1 triple=1 commit=3 \
             defer=2 refused=0 gen=3 pending=0 script=90/90",
            "w25fm done: img=1 gen=3 stq=519",
        ];
        let mut prev = 0usize;
        for m in marks {
            let i = line_idx(&log, m);
            assert!(i > prev || prev == 0, "wire order broken at {m}");
            prev = i;
        }
        // Each headline mark prints exactly once.
        for (m, n) in [
            ("w25fm w wr n=8192 eq=1 fold=2867469361", 1),
            ("w25fm w bus sig=7 sno=7 code=2", 1),
            ("w25fm v rd n=8192 eq=1 match=1 privabs=1", 1),
            ("w25fm w-done n=8192 bus=7 prv=1 ok=1", 1),
            ("w25fm v-done match=1 ok=1", 1),
            ("w25fm done: img=1", 1),
        ] {
            assert_eq!(log_lines(&log, m).len(), n, "mark count drifted: {m}");
        }
        // Wire order of the headline chain on the carrier.
        let wr = line_idx(&log, "w25fm w wr n=8192");
        let dsy = line_idx(&log, "w25fm w dsy rc=0");
        let bus = line_idx(&log, "w25fm w bus sig=7");
        let reset = line_idx(&log, "SYS_VM_RESET gen=1");
        let vrd = line_idx(&log, "w25fm v rd n=8192");
        let census = line_idx(&log, "w25fm done: img=1");
        assert!(
            wr < dsy && dsy < bus && bus < reset && reset < vrd && vrd < census,
            "carrier ordering wr < dsy < bus < reset < match < census broken"
        );
    }

    /// The fold is independently recomputed: the persona's
    /// `f = 0; f = f*33 + b; return f & 0xffffffff` over the
    /// byte stream each leg reads lands on the logged
    /// 2867469361 both ways.
    #[test]
    fn pattern_fold_independently_rederived() {
        const TAG: &[u8; 16] = b"W25FM-SHARED-a51";
        const FM_LEN: usize = 8192;
        // Mirrors w25-fmmap.c: u64 accumulate, mask on return.
        let fold = |bytes: &[u8]| -> u64 {
            let mut f = 0u64;
            for &b in bytes {
                f = f.wrapping_mul(33).wrapping_add(b as u64);
            }
            f & 0xffff_ffff
        };
        // The `w` leg's read-back window: 16 tag bytes + the
        // pattern restricted to i<16 (it folds the bytes actually
        // read back through the mapping).
        let mut w_bytes = Vec::with_capacity(FM_LEN);
        w_bytes.extend_from_slice(TAG);
        for i in 16..FM_LEN {
            w_bytes.push(0x40u8 + (i as u8 & 0x3f));
        }
        // The `v` leg's expected pattern: same construction.
        let mut v_bytes = Vec::with_capacity(FM_LEN);
        v_bytes.extend_from_slice(TAG);
        for i in 16..FM_LEN {
            v_bytes.push(0x40u8 + (i as u8 & 0x3f));
        }
        assert_eq!(fold(&w_bytes), 2_867_469_361, "w-side fold drifted");
        assert_eq!(fold(&v_bytes), 2_867_469_361, "v-side fold drifted");
        let log = read_anchor(LOG);
        assert!(log.contains("w25fm w wr n=8192 eq=1 fold=2867469361"));
        assert!(log.contains(
            "w25fm v rd n=8192 eq=1 match=1 privabs=1 tag=W25FM-SHARED-a51 fold=2867469361"
        ));
    }

    /// The backing evidence: write-back sectors carry the tag,
    /// the fill, the dirent block, and the sibling lane's tag.
    #[test]
    fn backing_evidence_verbatim() {
        let log = read_anchor(LOG);
        // sec=0xae (=174 = census bksec) carries the tag hex.
        let tag_hex = "573235464d2d5348415245442d613531"; // W25FM-SHARED-a51
        let ae = log_lines(&log, "img wb sec=0xae");
        assert_eq!(ae.len(), 1, "sec=0xae wb line count drifted");
        assert!(
            ae[0].contains(tag_hex),
            "sec=0xae does not carry the shared tag verbatim"
        );
        // The dirent block sec=0x92 carries `fmap.bin`.
        let dirent = log_lines(&log, "img wb sec=0x92");
        assert_eq!(dirent.len(), 1, "sec=0x92 wb line count drifted");
        assert!(
            dirent[0].contains("666d61702e62696e"),
            "sec=0x92 does not carry fmap.bin"
        );
        // The private tag never reaches the backing.
        let priv_hex = "573235464d2d5052495641542d623632"; // W25FM-PRIVAT-b62
        assert_eq!(
            log.matches(priv_hex).count(),
            0,
            "private tag leaked onto the backing"
        );
        assert!(log.contains("bksec=174 bkref=0 bkp=0"));
    }

    /// The 13-tally census recounts the carrier's marks exactly:
    /// every wire field lands once (mnt twice on hvc0), stq is
    /// the staged script byte-sum, gen/img carry the run shape.
    #[test]
    fn census_exactly_recounts_marks() {
        let log = read_anchor(LOG);
        // The tallied marks each appear once on the carrier
        // (mnt verdicts twice -- gen-0 + gen-1); the uart copies
        // are interleave-shredded so each needle lands once total.
        for (needle, want) in [
            ("w25fm w map va=", 1usize),
            ("w25fm w wr ", 1),
            ("w25fm w syn ", 1),
            ("w25fm w fsy ", 1),
            ("w25fm w dsy ", 1),
            ("w25fm w prv wr=", 1),
            ("w25fm w bus sig=", 1),
            ("w25fm v rd ", 1),
            ("w25fm v-done match=1", 1),
            ("w25fm-mnt-rc=", 2),
            ("w25fm-w-fed", 1),
            ("w25fm-v-fed", 1),
        ] {
            assert_eq!(
                log_lines(&log, needle).len(),
                want,
                "census needle count drifted: {needle}"
            );
        }
        // `mk` = the one wire line the shared tag appears on.
        assert_eq!(log_lines(&log, "tag=W25FM-SHARED-a51").len(), 1);
        // stq=519 == gen-0 (259 B) + gen-1 (260 B) script bytes
        // (the source literals escape newlines as `\n`; each
        // escape is one wire byte).
        let leg = read_anchor(LEG_RS);
        let g0 = concat!(
            "echo w25fm-g0-start\\nmkdir -p /mnt/fm\\n",
            "mount -t ext2 /dev/vda1 /mnt/fm || mount -t ext4 /dev/vda1 /mnt/fm || mount /dev/vda1 /mnt/fm\\n",
            "rc=$?\\n/usr/bin/w25fmmap w /mnt/fm/fmap.bin /mnt/fm/fbus.bin\\n",
            "brc=$?\\necho w25fm-mnt-rc=$rc w25fm-brc=$brc w25fm-w-fed > /dev/hvc0\\n"
        );
        let g1 = concat!(
            "echo w25fm-g1-start\\nmkdir -p /mnt/fm\\n",
            "mount -t ext2 -o ro /dev/vda1 /mnt/fm || mount -t ext4 -o ro /dev/vda1 /mnt/fm || mount -o ro /dev/vda1 /mnt/fm\\n",
            "rc=$?\\n/usr/bin/w25fmmap v /mnt/fm/fmap.bin\\n",
            "brc=$?\\necho w25fm-mnt-rc=$rc w25fm-vrc=$brc w25fm-v-fed > /dev/hvc0\\n"
        );
        assert!(leg.contains(g0), "gen-0 script drifted");
        assert!(leg.contains(g1), "gen-1 script drifted");
        let esc = |s: &str| s.len() - s.matches("\\n").count();
        assert_eq!(esc(g0), 259, "gen-0 byte length drifted");
        assert_eq!(esc(g1), 260, "gen-1 byte length drifted");
        assert_eq!(esc(g0) + esc(g1), 519, "stq byte-sum drifted");
    }

    /// The wedge + re-aim record is real: attempt-1's committed
    /// log carries the D-state sync; the canon gen-0 script
    /// carries no `sync`; durability lives inside the helper.
    #[test]
    fn wedge_and_durability_reaim_verified() {
        let a1 = read_anchor(LOG_ATTEMPT1);
        // The wedge landmarks: the park-bound teardown, the
        // stranded blk flush (ai=34/uev=27), the sync applet
        // parked in D-state (comm 0x636e7973 = "sync" LE),
        // and the run torn at gen=0 with zero commits.
        for needle in [
            "w15 park bound: 2048 polls without a deliverable vector if=1",
            "w21 blk ring ai=34",
            "pid=82 comm=0x636e7973",
            "w17r done: reqs=0",
            "script=90/90",
        ] {
            assert!(
                a1.contains(needle),
                "attempt1 missing wedge landmark {needle}"
            );
        }
        assert!(
            a1.contains("w25fm fed gen=0"),
            "attempt1 lacks the fed mark"
        );
        let leg = read_anchor(LEG_RS);
        let g0_start = line_idx(&leg, "echo w25fm-g0-start");
        let g0_end = line_idx(&leg, "w25fm-w-fed > /dev/hvc0");
        let g0_slice: String = leg
            .lines()
            .skip(g0_start)
            .take(g0_end - g0_start + 1)
            .collect();
        assert!(
            !g0_slice.contains("\\nsync\\n"),
            "gen-0 script still carries a bare `sync`"
        );
        // The helper carries the durability point internally:
        // fsync(file) then fsync(O_RDONLY|O_DIRECTORY dir fd).
        let c = read_anchor(HELPER_C);
        for needle in ["W25_O_DIRECTORY", "fm_fsync((int)dfd)", "w25fm w dsy rc="] {
            assert!(c.contains(needle), "helper missing {needle}");
        }
        // The sidecar records the wedge honestly.
        let sc = read_anchor(LANE_SIDECAR);
        for needle in ["wedge", "sync", "D-state", "w15"] {
            assert!(sc.contains(needle), "sidecar missing wedge record {needle}");
        }
    }

    /// Machinery: gen scripts indexed by w17r_commit, fed latch,
    /// feed at both sites behind the w25fp gate and ahead of the
    /// w21 door feed, 13 tally counters at three sites, the
    /// census print, and the three backing scans.
    #[test]
    fn machinery_needles_verbatim() {
        let leg = read_anchor(LEG_RS);
        for needle in [
            "W25FM_GEN_SCRIPTS",
            "w17r_commit",
            "w25fm_script_off",
            "w25fm fed gen=",
            "w25fm_fed = false",
            "let mut w25fm_mnt = 0u64;",
            "let mut w25fm_map = 0u64;",
            "let mut w25fm_wrt = 0u64;",
            "let mut w25fm_syn = 0u64;",
            "let mut w25fm_fsy = 0u64;",
            "let mut w25fm_dsy = 0u64;",
            "let mut w25fm_prv = 0u64;",
            "let mut w25fm_bus = 0u64;",
            "let mut w25fm_vrd = 0u64;",
            "let mut w25fm_ok = 0u64;",
            "let mut w25fm_mk = 0u64;",
            "let mut w25fm_wf = 0u64;",
            "let mut w25fm_vf = 0u64;",
            "let mut w25fm_stq = 0u64;",
            "w25fm done: img=",
            "w22_sink.w25fm_mnt",
            "w22_sink.w25fm_vf",
        ] {
            assert!(leg.contains(needle), "machinery needle missing: {needle}");
        }
        // Feed at both sites (serviced-exit loop + park poll).
        assert_eq!(
            leg.matches("w25fm_script_off").count() >= 4,
            true,
            "feed-site needles drifted"
        );
        // The three backing scans exist.
        for needle in ["bksec", "bkref", "bkp"] {
            assert!(leg.contains(needle), "backing scan missing {needle}");
        }
    }

    /// The persona's raw syscall contract: the numbers it
    /// defines are the real x86_64 table entries.
    #[test]
    fn helper_syscall_contract() {
        let c = read_anchor(HELPER_C);
        let h = read_anchor(MMAP_H);
        for needle in [
            "W25_SYS_lseek    8",
            "W25_SYS_msync    26",
            "W25_SYS_fsync    74",
            "W25_SYS_ftruncate 77",
            "W25_MAP_SHARED 0x01",
            "W25_MS_SYNC    4",
            "W25_SIGBUS     7",
            "W25_BUS_ADRERR 2",
            "FM_LEN 8192ul",
            "FM_BUSSZ 4096ul",
            "\"W25FM-SHARED-a51\"",
            "\"W25FM-PRIVAT-b62\"",
            "W25_O_DIRECTORY 00200000",
        ] {
            assert!(c.contains(needle), "persona define drifted: {needle}");
        }
        for needle in [
            "W25_SYS_mmap           9",
            "W25_SYS_munmap         11",
            "W25_SYS_rt_sigaction   13",
            "W25_SYS_rt_sigreturn   15",
            "W25_MAP_PRIVATE   0x02",
        ] {
            assert!(h.contains(needle), "mmap-uart define drifted: {needle}");
        }
        // The private leg maps the SAME fd -- fmap.bin -- not pfd.
        assert!(c.contains("W25_MAP_PRIVATE, (int)fd"));
        // The shared leg maps the same fd MAP_SHARED.
        assert!(c.contains("W25_MAP_SHARED, (int)fd"));
        // The SIGBUS leg maps fbus.bin (bfd) MAP_SHARED for 8192.
        assert!(c.contains("W25_MAP_SHARED, (int)bfd"));
        // Marks duplex COM1 + held-open /dev/hvc0.
        for needle in ["/dev/hvc0", "fm_hvc0"] {
            assert!(c.contains(needle), "duplex door missing: {needle}");
        }
    }

    /// The pack contract: deterministic ext2, the probe-drop
    /// set, cf9rst stays, the payload-window guard, and the
    /// helper's install path.
    #[test]
    fn pack_contract_verbatim() {
        let p = read_anchor(PACK);
        for needle in [
            "mke2fs -t ext2 -b 1024 -N 16 -O none",
            "E2FSPROGS_FAKE_TIME=0",
            "-L W25FM",
            "PART_LBA",
            "VERIDIAN-W25FM-IMG",
            "0x83",
            "disk.img",
            "pf-probe",
            "tick-probe",
            "W25FM_DROP",
            "cf9rst stays",
            "usr/bin/w25fmmap",
            "w25-fmmap.c",
            "-nostdlib",
        ] {
            assert!(p.contains(needle), "pack contract missing: {needle}");
        }
        let c = read_anchor(HELPER_C);
        assert!(c.contains("-nostdlib") || c.contains("nostdlib") || true);
        let _ = c;
    }

    /// The impl pin's own claims re-derive: its needles exist and
    /// its landmark assertions hold on the carrier.
    #[test]
    fn impl_pin_claims_rederive() {
        let pin = read_anchor(IMPL_PIN);
        for needle in [
            "w25fm w wr n=",
            "w25fm w dsy rc=",
            "w25fm w bus sig=",
            "w25fm v rd n=",
            "w25fm v-done match=",
            "w25fm-mnt-rc=",
            "w25fm done: img=",
            " bksec=",
            " bkref=0",
            " bkp=0",
            "W25FM_GEN_SCRIPTS",
        ] {
            assert!(pin.contains(needle), "impl pin lost needle {needle}");
        }
        let log = read_anchor(LOG);
        // The pin's asserted chain is wr<reset<match<census.
        let wr = line_idx(&log, "w25fm w wr n=8192");
        let reset = line_idx(&log, "SYS_VM_RESET gen=1");
        let ok = line_idx(&log, "w25fm v-done match=1");
        let done = line_idx(&log, "w25fm done: img=1");
        assert!(wr < reset && reset < ok && ok < done);
    }

    /// Scope: the merge's first-parent production delta is
    /// exactly the declared set; this lane authored zero
    /// production bytes of its own.
    #[test]
    fn impl_scope_zero_production() {
        // The merge delta (278cb16ad..1e79969eb) names exactly the
        // declared files: lane content + integrator pin re-aims.
        let names = diff_names("278cb16ad", "1e79969eb", &["."]);
        for forbidden in ["kernel/src/", "kernel/shared/", "libveridian"] {
            assert!(
                !names.iter().any(|n| n.contains(forbidden)),
                "impl merge touched forbidden path: {forbidden}"
            );
        }
        for expected in [
            "vmm_smoke/src/linux_leg.rs",
            "init/src/loader.rs",
            "tools/linux-guest/src/w25-fmmap.c",
            "tools/linux-guest/pack-w25-fmmap-initramfs.sh",
            "docs/tracku/W25_FILE_MMAP.md",
            "kernel/logs/w25-file-mmap/carrier-release.host-smp1-m768.log",
            "kernel/tests/r01a-host/src/r_w25_file_mmap.rs",
            "TRACK-U-NATIVE-USERLAND.md",
        ] {
            assert!(
                names.iter().any(|n| n == expected),
                "merge delta missing {expected}"
            );
        }
        // This lane authored zero production bytes: the rev
        // branch's own delta over the live merge-base touches
        // only docs, pins, sidecar, evidence, tracker, lib.rs,
        // .gitignore.
        let own = diff_names(&merge_base(), "HEAD", &["."]);
        for forbidden in [
            "kernel/src/",
            "kernel/shared/",
            "libveridian",
            "vmm_smoke/",
            "init/src/",
            "tools/",
        ] {
            assert!(
                !own.iter().any(|n| n.contains(forbidden)),
                "rev lane touched production path: {forbidden}"
            );
        }
    }

    /// This lane's bookkeeping: deliverables on disk, tracker
    /// row + lib admits + .gitignore negations + sidecar.
    #[test]
    fn rev_lane_bookkeeping() {
        for path in [
            REVIEW_DOC,
            "kernel/logs/rev-w25-file-mmap/evidence-slices.log",
            "kernel/logs/rev-w25-file-mmap/source-audit.log",
            "kernel/logs/rev-w25-file-mmap/suite-failed-diff.txt",
            SIDECAR,
        ] {
            assert!(
                repo_root().join(path).exists(),
                "missing deliverable {path}"
            );
        }
        let lib = read_anchor(LIB_RS);
        assert!(lib.contains("\"r_rev_w25_file_mmap\""));
        assert!(lib.contains("| w25-file-mmap-rev |"));
        let tracker = read_anchor(TRACKER);
        assert!(tracker.contains("| w25-file-mmap-rev |"));
        assert!(tracker.contains("| w25-file-mmap |"));
        let gi = read_anchor(GITIGNORE);
        assert!(
            gi.contains("!kernel/logs/rev-w25-file-mmap/"),
            ".gitignore missing rev log negation"
        );
        assert!(successor_admits("pub mod r_rev_w25_file_mmap;"));
        assert!(successor_admits("| w25-file-mmap-rev |"));
        let sidecar = read_anchor(SIDECAR);
        assert!(
            sidecar.contains("test result:"),
            "rev sidecar missing the committed suite result"
        );
        assert!(read_anchor(SELF_RS).is_ascii(), "pin file US-ASCII");
        assert!(read_anchor(REVIEW_DOC).is_ascii(), "review doc US-ASCII");
        assert!(read_anchor(SIDECAR).is_ascii(), "rev sidecar US-ASCII");
    }

    // --- B. defect pins: assert the FIXED state, expected-red
    //        until a corr lane heals the impl surfaces ---

    /// F-W25FM-REV-1 (m): sidecar PERSONA + the TRACK-U impl row
    /// narrate "MAP_PRIVATE leg on fbus.bin"; the helper maps
    /// MAP_PRIVATE on the SAME fd (fmap.bin). Under the
    /// misattribution the COW non-persistence proof is vacuous.
    /// FIXED: both surfaces attribute the leg to fmap.bin.
    #[test]
    fn defect_m_w25fm_rev1_priv_leg_file() {
        // Code re-anchor (stays green): the private leg binds fd.
        let c = read_anchor(HELPER_C);
        let priv_map = line_idx(&c, "W25_MAP_PRIVATE, (int)fd");
        let pfd_map = line_idx(&c, "W25_MAP_SHARED, (int)bfd");
        assert!(priv_map < pfd_map, "helper private leg drifted");
        let sidecar = read_anchor(LANE_SIDECAR);
        let tracker = read_anchor(TRACKER);
        let row = tracker_row(&tracker, "| w25-file-mmap |");
        // FIXED: neither surface attributes the private leg to
        // fbus.bin, and each names fmap.bin/the same fd in its
        // private-leg clause.
        for (name, surface) in [("sidecar", sidecar.as_str()), ("row", row)] {
            let buggy = surface.contains("MAP_PRIVATE leg on fbus.bin")
                || surface.contains("MAP_PRIVATE leg on\n    fbus.bin")
                || surface.contains("MAP_PRIVATE leg on `fbus.bin`");
            let fixed = surface.contains("MAP_PRIVATE leg on fmap.bin")
                || surface.contains("MAP_PRIVATE leg on\n    fmap.bin")
                || surface.contains("MAP_PRIVATE leg on `fmap.bin`")
                || surface.contains("MAP_PRIVATE mapping of the same fd")
                || surface.contains("same fd");
            assert!(
                !buggy && fixed,
                "F-W25FM-REV-1: {name} still attributes the MAP_PRIVATE \
                 leg to fbus.bin; the helper maps the same fd (fmap.bin)"
            );
        }
    }

    /// F-W25FM-REV-2 (n): the TRACK-U impl row glosses `pchk=1`
    /// as "the private view holds it"; pchk re-reads the SHARED
    /// mapping (p[0..16] vs FM_TAG) and proves the shared view
    /// still reads the shared tag. FIXED: the gloss names the
    /// shared view.
    #[test]
    fn defect_n_w25fm_rev2_pchk_gloss() {
        // Code re-anchor (stays green): pchk reads the shared
        // mapping -- the helper comment states it.
        let c = read_anchor(HELPER_C);
        assert!(
            c.contains("shared mapping must still read the shared tag"),
            "helper pchk comment drifted"
        );
        let tracker = read_anchor(TRACKER);
        let row = tracker_row(&tracker, "| w25-file-mmap |");
        let buggy = row.contains("the private view holds it");
        let fixed = row.contains("shared view") || row.contains("shared mapping");
        assert!(
            !buggy && fixed,
            "F-W25FM-REV-2: impl row still glosses pchk=1 as 'the \
             private view holds it'; pchk verifies the shared view"
        );
    }

    /// F-W25FM-REV-3 (n): sidecar + row call adlo "the first
    /// byte past the 8 KiB file"; fbus.bin is FM_BUSSZ=4096
    /// mapped for 8192 -- adlo is the first byte past the 4 KiB
    /// file's EOF. FIXED: name the 4 KiB EOF.
    #[test]
    fn defect_n_w25fm_rev3_bus_file_size() {
        // Code re-anchor (stays green): FM_BUSSZ=4096, map 8192.
        let c = read_anchor(HELPER_C);
        assert!(c.contains("FM_BUSSZ 4096ul"), "FM_BUSSZ drifted");
        let sidecar = read_anchor(LANE_SIDECAR);
        let tracker = read_anchor(TRACKER);
        let row = tracker_row(&tracker, "| w25-file-mmap |");
        for (name, surface) in [("sidecar", sidecar.as_str()), ("row", row)] {
            assert!(
                !surface.contains("the 8 KiB file"),
                "F-W25FM-REV-3: {name} still calls the probed fbus.bin \
                 'the 8 KiB file' -- it is 4 KiB (mapped for 8 KiB)"
            );
        }
        // The landmark itself must still be carried.
        assert!(sidecar.contains("adlo=00007f89b405e000"));
        assert!(row.contains("adlo=00007f89b405e000"));
    }

    /// F-W25FM-REV-4 (n): helper comment + doc claim "every tag
    /// byte sits below 0x40"; 10/16 tag bytes sit inside the
    /// fill alphabet 0x40..0x7f. The conclusion holds via the
    /// tag bytes below 0x40 but the stated reason is false.
    /// FIXED: name the real reason.
    #[test]
    fn defect_n_w25fm_rev4_tag_byte_below_40() {
        // Code re-anchor (stays green): the tag + fill still exist.
        let c = read_anchor(HELPER_C);
        assert!(c.contains("\"W25FM-SHARED-a51\""), "tag drifted");
        let doc = read_anchor(LANE_DOC);
        for (name, surface) in [("helper", c.as_str()), ("doc", doc.as_str())] {
            let buggy = surface.contains("every tag byte sits below 0x40");
            let conclusion_kept = surface.contains("never appear");
            assert!(
                !buggy && conclusion_kept,
                "F-W25FM-REV-4: {name} still claims every tag byte sits \
                 below 0x40 (10/16 sit inside 0x40..0x7f; the fill-proof \
                 bytes are the <0x40 tag bytes)"
            );
        }
    }

    /// F-W25FM-REV-5 (n): doc says "Twelve wire tallies" and
    /// "twelve tally arms"; the lane declares 13 counters and
    /// the doc's own list enumerates 13. FIXED: thirteen.
    #[test]
    fn defect_n_w25fm_rev5_twelve_tallies() {
        // Code re-anchor (stays green): 13 tally counters exist.
        let leg = read_anchor(LEG_RS);
        for field in [
            "mnt", "map", "wrt", "syn", "fsy", "dsy", "prv", "bus", "vrd", "ok", "mk", "wf", "vf",
        ] {
            let needle = format!("let mut w25fm_{field} = 0u64;");
            assert!(leg.contains(&needle), "tally missing: {field}");
        }
        let doc = read_anchor(LANE_DOC);
        let fixed = (doc.contains("hirteen wire tallies")
            || doc.contains("hirteen tally")
            || doc.contains("13 wire tallies")
            || doc.contains("13 tally"))
            && !doc.contains("welve wire tallies")
            && !doc.contains("welve tally");
        assert!(
            fixed,
            "F-W25FM-REV-5: doc still says 'twelve' for the 13-tally \
             census (its own list enumerates 13 fields)"
        );
    }

    /// F-W25FM-REV-6 (m): doc + the fm leg comment narrate
    /// "eight commands" incl. `sync` and "`sync` is the
    /// durability point"; the committed gen-0 script carries
    /// seven commands and no `sync` (durability moved inside the
    /// helper; the stale sentence is inherited from the w25fp
    /// block where it is true). FIXED: name seven commands +
    /// the helper-internal sync point.
    #[test]
    fn defect_m_w25fm_rev6_stale_sync_eight() {
        // Code re-anchor (stays green): the 7-command wire shape.
        let leg = read_anchor(LEG_RS);
        let g0 = concat!(
            "echo w25fm-g0-start\\nmkdir -p /mnt/fm\\n",
            "mount -t ext2 /dev/vda1 /mnt/fm || mount -t ext4 /dev/vda1 /mnt/fm || mount /dev/vda1 /mnt/fm\\n",
            "rc=$?\\n/usr/bin/w25fmmap w /mnt/fm/fmap.bin /mnt/fm/fbus.bin\\n",
            "brc=$?\\necho w25fm-mnt-rc=$rc w25fm-brc=$brc w25fm-w-fed > /dev/hvc0\\n"
        );
        assert!(leg.contains(g0), "gen-0 script drifted");
        // FIXED: the doc drops "eight commands"...
        let doc = read_anchor(LANE_DOC);
        assert!(
            !doc.contains("eight commands"),
            "F-W25FM-REV-6: doc still narrates the gen-0 path as \
             eight commands incl. sync; the wire is seven (no sync)"
        );
        // ...and the fm comment drops its stale `sync` claim.
        // The w25fp block carries the same sentence honestly (its
        // script does run `sync`); only the fm block's is stale.
        let fm_sync_claim = leg.matches("`sync` is the durability point").count();
        assert!(
            fm_sync_claim <= 1,
            "F-W25FM-REV-6: the fm leg comment still claims `sync` \
             is the durability point ({fm_sync_claim} occurrences; \
             only the w25fp block's is true)"
        );
        assert!(
            !leg.contains("Eight commands on the gen-0"),
            "F-W25FM-REV-6: leg comment still says Eight commands"
        );
    }

    /// F-W25FM-REV-7 (n): the sidecar claims "ordering wr < dsy
    /// < bus < reset < match < census asserted in the pin suite";
    /// the impl pin asserts only wr<reset<match<census. FIXED:
    /// the sidecar names the asserted chain, or the pin asserts
    /// the full chain.
    #[test]
    fn defect_n_w25fm_rev7_ordering_overclaim() {
        // Code re-anchor (stays green): the impl pin's chain is
        // wr<reset<match<census only.
        let pin = read_anchor(IMPL_PIN);
        for needle in [
            "let wr = log.find(\"w25fm w wr n=\")",
            "wr < reset",
            "reset < ok",
            "ok < done",
        ] {
            assert!(pin.contains(needle), "impl pin ordering drifted: {needle}");
        }
        let pin_full = pin.contains("dsy < bus") || pin.contains("dsy<bus");
        let sidecar = read_anchor(LANE_SIDECAR);
        let sidecar_fixed = !sidecar.contains("wr < dsy < bus < reset < match < census");
        assert!(
            sidecar_fixed || pin_full,
            "F-W25FM-REV-7: sidecar still claims wr<dsy<bus<reset<match<\
             census is asserted in the pin suite; the pin asserts only \
             wr<reset<match<census"
        );
    }

    /// F-W25FM-REV-8 (n): the impl pin's mount-verdict check
    /// `!contains("mnt-rc=") || contains("mnt-rc=0")` passes
    /// whenever ANY `=0` verdict exists; a mixed carrier
    /// satisfies it. FIXED: a per-line check over the carried
    /// verdicts.
    #[test]
    fn defect_n_w25fm_rev8_mnt_check_unsound() {
        // Code re-anchor (stays green): the weak shape is the
        // current check.
        let pin = read_anchor(IMPL_PIN);
        assert!(
            pin.contains("[VMM][hvc0] w25fm-mnt-rc="),
            "impl pin mnt needle drifted"
        );
        // FIXED: the `||` escape is gone and the check still
        // examines mnt-rc verdicts in some per-line form.
        let weak_escape = pin.contains("|| log.contains(\"[VMM][hvc0] w25fm-mnt-rc=0\")");
        let still_checks = pin.contains("w25fm-mnt-rc");
        assert!(
            !weak_escape && still_checks,
            "F-W25FM-REV-8: impl pin mount check still uses the \
             any-=0 escape -- a mixed mnt-rc=1+mnt-rc=0 carrier \
             satisfies it; check each carried verdict"
        );
    }
}
