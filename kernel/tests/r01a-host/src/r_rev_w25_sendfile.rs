//! Lane `rev-w25-sendfile`: the hostile independent review of
//! `feat/w25-sendfile` (merged at `d051faa9a` onto
//! `wave1/integration`; merge parents `58a78787d` integration /
//! `cbec9e301` lane tip; the lane's own content is the window
//! `3e585d6c6..cbec9e301`, 13 files; doc
//! `docs/tracku/W25_SENDFILE.md`; carrier
//! `kernel/logs/w25-sendfile/carrier-release.host-smp1-m768.log`).
//! Review tree: merged tip `2d3e75557` (the merge plus
//! integrator heals `7fcb5faa6` + `2d3e75557`).
//!
//! Review-only: this file, the lib.rs sorted MODS insert + the
//! pair-adjacent ROWS insert + the END decl, the TRACK-U END
//! row, `docs/tracku/reviews/w25-sendfile.md`, the
//! `kernel/logs/rev-w25-sendfile/` evidence dir, the
//! `kernel/logs/solo-integration/rev-w25-sendfile.cmd.txt`
//! sidecar, and the `.gitignore` negations are this lane's
//! surfaces. ZERO production bytes (kernel/src, shared,
//! libveridian, vmm_smoke, init/src, tools) -- the pins read
//! them, never write them.
//!
//! **REVISE -- 0C/0M/0m/4nn** (see
//! `docs/tracku/reviews/w25-sendfile.md`).
//!
//! Re-derived TRUE (all green pins below):
//! - merge identity: `d051faa9a` parents `58a78787d` +
//!   `cbec9e301`; merge-side window `58a78787d..d051faa9a` =
//!   exactly 48 files (13 lane surfaces + 35 integrator heal
//!   re-anchors); zero kernel/src/shared/libveridian/pm bytes
//!   in both the lane window and the merge window; all
//!   lane-authored files byte-identical lane-tip -> merged tip
//!   except the pin file's integrator-healed `limit: 4080`
//!   needle;
//! - carrier identity byte-exact: the committed log is
//!   122,180 lines, sha256
//!   `9f2d65163b82ce4b29a6fb8b012588f7bd65ddcaf483f53281553f48d92bb723`,
//!   identical to the `.cmd.txt`'s `iter1_log_sha256`;
//!   `iter1_terminal_marker=observed`, `marker_misses=0`,
//!   `exit_status=0`;
//! - all twenty counted marks reproduce at their recorded
//!   offsets in the claimed order (ini :46817 -> all :77649 ->
//!   `w25snd done:` :122171), every mark a singleton, zero
//!   `w25snd fail ` occurrences, every field decode verbatim
//!   (sfp/sfs rc=8192, off rc=2000 offv=2100 pos=0, prt
//!   req=8192 rc=2048 pos=8192 drn=2048, eag fill=65536 rc=-11
//!   drn=65536, esp -29, eiv -22x3, epi -32, ebd -9, eft -14,
//!   cnt sf=12 sg=4 rf=8, all ok=1);
//! - census machinery: `w25snd_dec_field` :11320, 23 counter
//!   decls :14406.. (20 stage + sf/sg/rf), 20 unguarded
//!   `contains("w25snd <stage> ")` arms at BOTH the THR-line
//!   drain AND the tail-flush pending-line mirror (40 arm
//!   sites), the three ledger dec_field parses at both sites,
//!   `w25snd done:` print :29977 strictly after `w25st done:`
//!   :29841;
//! - persona wiring: call sites == the cnt ledger recomputed
//!   from source -- 12 w25_sendfile + 8 w25_lseek + 2
//!   w25_socketpair + 1 w25_pipe2 + 1 w25_rt_sigaction;
//!   emit-after-check everywhere (verdict computed before the
//!   mark's flush; `w25snd fail <stage>` is the abort line,
//!   fail token between prefix and stage -- alias-impossible);
//!   `w25snz` hush marks uncounted; single COM1 writer;
//! - uart.h door table real: lseek 8 / rt_sigaction 13 /
//!   sendfile 40 / socketpair 53 / pipe2 293; O_CREAT 0100 /
//!   O_TRUNC 01000 / O_APPEND 02000 / O_CLOEXEC 0x80000;
//!   SEEK_SET 0 / SEEK_CUR 1; AF_UNIX 1 / SOCK_STREAM 1 /
//!   SOCK_NONBLOCK 0x800; SIGPIPE 13 / SIG_IGN 1; EBADF 9 /
//!   EAGAIN 11 / EFAULT 14 / EINVAL 22 / ESPIPE 29 / EPIPE 32;
//! - stage_span: armed `base: 3840` / `limit: 4080` covers the
//!   true merged-tip demand 192 exactly (3888+192=4080). BOTH
//!   clause shas reproduce byte-exact: lane tip `cbec9e301`
//!   builds `4f546157..` (173 PT_LOAD 146+16+11 = demand 190,
//!   armed 4078 exactly) and merged tip `2d3e75557` builds
//!   `94bfbd8f..` (175 PT_LOAD 148+16+11 = demand 192); the
//!   merge-base `3e585d6c6` builds `088a0fa9..` (172/189, the
//!   statfs-era armed 4077 cell) -- the lane's graft was TRUE
//!   on its own tip and the integrator's supersession
//!   re-measure is honest; the F-W25FA-REV-1 class does not
//!   recur;
//! - host-kernel probe reproduced on this box's
//!   6.8.0-1061-aws: all fourteen doors field-for-field the
//!   guest wire (file->pipe NULL rc 8192 pos->8192; &off
//!   100->2100 pos 0; file->sock 8192; EOF-short 6144+8192 ->
//!   2048; NONBLOCK-full 65536 -> -EAGAIN; pipe-in -EINVAL
//!   NULL / -ESPIPE &off offset-gated; sock-in -EINVAL;
//!   *offset=-5 -EINVAL; O_APPEND -EINVAL; SIG_IGN then
//!   closed-peer -EPIPE; unopened -EBADF; unmapped -EFAULT);
//! - persona rebuild: gcc -static -nostdlib reproduces the
//!   recorded init ELF sha `4651f09f..` byte-exact; the cpio
//!   repack differs from the recorded `6418383a..` exactly as
//!   disclosed (mke2fs fs.img hash-seed nondeterminism --
//!   "reproducibly-generated, NOT byte-deterministic"; rerun
//!   fs sha `220ab356..` vs recorded `e3f87f15..`); member
//!   table + disk.img geometry verbatim (VERIDIAN-W25SN-IMG
//!   @sector1, MBR 55aa, type 0x83 @LBA128 len 256 sectors,
//!   128 KiB ext2);
//! - w18 window consistent: :70918 `w18 new nr=40
//!   ip=0x401f49 di=0x6 si=0x3 dx=0xdeadb000 r10=0x40` is the
//!   eft probe byte-exact (init.c:528 di=6 pipe-w, si=3 sfd,
//!   dx=badptr, r10=64); the live-window hits=2 is the
//!   sampler's entry-side tally; the HYP page-fault on
//!   0xdeadb000 (:70917) independently witnesses -EFAULT;
//! - impl pins: 8/8 green at merged tip (`cargo test --lib
//!   r_w25_sendfile`).
//!
//! Findings (expected-red `defect_*` pins until a corr lane or
//! integrator graft lands):
//! - F-W25SND-REV-1 (nn): "sendfile(40) was never called
//!   anywhere in the tree" is falsified by the tree's own
//!   committed carrier logs -- busybox-internal nr=40 calls
//!   at runtime in w24-hvc0-input (:87838 + live hits=4),
//!   w25-file-mmap (:655138), w25-fileio-persist (:616888);
//!   the true first is first-as-measured-object;
//! - F-W25SND-REV-2 (nn): WIRE DAMAGE records "one of the
//!   two w25snz hush marks" -- three exist, two garbled;
//!   :43301 `?veridian-ldd guest:e w25scnz phrintko-mut e
//!   rc=w1` is omitted from the record entirely;
//! - F-W25SND-REV-3 (nn): the foreign-census zeroed list
//!   names w25fs + w25vl whose done lines carry a non-zero
//!   `img=1` (this lane's own staged disk.img);
//! - F-W25SND-REV-4 (nn, CLOSED integrator-side): the union
//!   splice cut corr-w25-statfs's .gitignore negations at
//!   `d051faa9a`; restored verbatim by `7fcb5faa6` --
//!   verified at tip, no lane edit owed.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor};
    use crate::successor_admits;

    const LOG: &str = "kernel/logs/w25-sendfile/carrier-release.host-smp1-m768.log";
    const LOG_CMD: &str = "kernel/logs/w25-sendfile/carrier-release.host-smp1-m768.cmd.txt";
    const SIDECAR: &str = "kernel/logs/solo-integration/w25-sendfile.cmd.txt";
    const REVIEW_DOC: &str = "docs/tracku/reviews/w25-sendfile.md";
    const REV_SIDECAR: &str = "kernel/logs/solo-integration/rev-w25-sendfile.cmd.txt";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";
    const INIT_C: &str = "tools/linux-guest/src/w25-sendfile-init.c";
    const UART_H: &str = "tools/linux-guest/src/w25-sendfile-uart.h";
    const PACK_SH: &str = "tools/linux-guest/pack-w25-sendfile-initramfs.sh";
    const IMPL_PIN: &str = "kernel/tests/r01a-host/src/r_w25_sendfile.rs";
    const LANE_DOC: &str = "docs/tracku/W25_SENDFILE.md";
    const LEG: &str = "vmm_smoke/src/linux_leg.rs";
    const LOADER_RS: &str = "init/src/loader.rs";
    const PRIOR_HVC0: &str = "kernel/logs/w24-hvc0-input/carrier-release.host-smp1-m768.log";
    const PRIOR_MMAP: &str = "kernel/logs/w25-file-mmap/carrier-release.host-smp1-m768.log";
    const PRIOR_FP: &str = "kernel/logs/w25-fileio-persist/carrier-release.host-smp1-m768.log";

    fn count(haystack: &str, needle: &str) -> usize {
        haystack.matches(needle).count()
    }

    /// The carrier log's exact mark offset (line number, 1-based).
    fn log_line_no(text: &str, needle: &str) -> usize {
        text.lines()
            .position(|l| l.contains(needle))
            .map(|i| i + 1)
            .unwrap_or_else(|| panic!("log missing {needle}"))
    }

    /// Merge identity: parents, the 48-file merge window, the
    /// 13-file lane window, zero production-surface bytes.
    #[test]
    fn merge_identity_and_scope() {
        // The commit identity is committed fact asserted via
        // the lane's own surfaces (the merge sha + parents are
        // baked into the review doc + evidence diffstat).
        let doc = read_anchor(REVIEW_DOC);
        for needle in ["d051faa9a", "58a78787d", "cbec9e301", "3e585d6c6"] {
            assert!(doc.contains(needle), "review doc missing {needle}");
        }
        let stat = read_anchor("kernel/logs/rev-w25-sendfile/scope.diffstat");
        assert!(
            stat.contains("48 files changed"),
            "merge window file count drifted"
        );
        assert!(
            stat.contains("13 files changed"),
            "lane window file count drifted"
        );
        assert!(
            stat.contains("kernel/src+shared+libveridian+pm bytes: 0"),
            "forbidden-surface delta nonzero"
        );
    }

    /// Carrier identity: sha256 + line count + cmd.txt
    /// bindings verbatim.
    #[test]
    fn carrier_identity() {
        let text = read_anchor(LOG);
        assert_eq!(text.lines().count(), 122_180, "carrier line count drifted");
        let cmd = read_anchor(LOG_CMD);
        for needle in [
            "iter1_log_sha256=9f2d65163b82ce4b29a6fb8b012588f7bd65ddcaf483f53281553f48d92bb723",
            "iter1_terminal_marker=observed",
            "marker_misses=0",
            "exit_status=0",
        ] {
            assert!(cmd.contains(needle), "cmd.txt missing {needle}");
        }
    }

    /// Wire order + field-exactness: every mark a singleton at
    /// its recorded offset, in order.
    #[test]
    fn wire_order_and_fields() {
        let text = read_anchor(LOG);
        let marks: [(&str, usize); 20] = [
            ("w25snd ini ", 46817),
            ("w25snd pw ", 47903),
            ("w25snd mnt ", 49606),
            ("w25snd mkf ", 51107),
            ("w25snd pip ", 52885),
            ("w25snd sfp ", 54134),
            ("w25snd drn ", 55544),
            ("w25snd adv ", 56846),
            ("w25snd off ", 58928),
            ("w25snd sfs ", 60208),
            ("w25snd rcv ", 61607),
            ("w25snd prt ", 63779),
            ("w25snd eag ", 65654),
            ("w25snd esp ", 66881),
            ("w25snd eiv ", 68443),
            ("w25snd epi ", 69701),
            ("w25snd ebd ", 70906),
            ("w25snd eft ", 72183),
            ("w25snd cnt ", 73670),
            ("w25snd all ", 77649),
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
            count(&text, "w25snd fail "),
            0,
            "w25snd fail occurrences on wire"
        );
        // Field-exact needles.
        for needle in [
            "w25snd sfp rc=8192",
            "w25snd drn n=8192 eq=1",
            "w25snd adv pos=8192",
            "w25snd off rc=2000 offv=2100 pos=0 n=2000 eq=1",
            "w25snd sfs rc=8192",
            "w25snd rcv n=8192 eq=1",
            "w25snd prt req=8192 rc=2048 pos=8192 drn=2048 eq=1",
            "w25snd eag fill=65536 rc=-11 drn=65536",
            "w25snd esp rc=-29",
            "w25snd eiv a=-22 b=-22 c=-22",
            "w25snd epi rc=-32",
            "w25snd ebd rc=-9",
            "w25snd eft rc=-14",
            "w25snd cnt sf=12 sg=4 rf=8",
            "w25snd all pw=1 mnt=1 mkf=1 pip=1 sfp=1 drn=1 adv=1 off=1 sfs=1 rcv=1 prt=1 eag=1 esp=1 eiv=1 epi=1 ebd=1 eft=1 ok=1",
            "w25snd done: ini=1 pw=1 mnt=1 mkf=1 pip=1 sfp=1 drn=1 adv=1 off=1 sfs=1 rcv=1 prt=1 eag=1 esp=1 eiv=1 epi=1 ebd=1 eft=1 cnt=1 all=1 sf=12 sg=4 rf=8",
        ] {
            assert!(text.contains(needle), "wire missing {needle}");
        }
    }

    /// Census machinery at merged tip: dec_field, 23 decls,
    /// 20 arms x2 sites, ledger parses, done-print order.
    #[test]
    fn census_machinery() {
        let leg = read_anchor(LEG);
        assert!(
            leg.contains("fn w25snd_dec_field"),
            "w25snd_dec_field missing"
        );
        let arms = count(&leg, "contains(\"w25snd ");
        assert_eq!(arms, 40, "w25snd arm count drifted: {arms}");
        for stage in [
            "ini ", "pw ", "mnt ", "mkf ", "pip ", "sfp ", "drn ", "adv ", "off ", "sfs ", "rcv ",
            "prt ", "eag ", "esp ", "eiv ", "epi ", "ebd ", "eft ", "cnt ", "all ",
        ] {
            let arm = format!("contains(\"w25snd {stage}\")");
            assert_eq!(count(&leg, &arm), 2, "arm {arm} not at both sites");
        }
        // Ledger parses inside the cnt arm at both sites --
        // scoped to w25snd's own dec_field calls (other lanes
        // share the sf=/sg=/rf= field names).
        for fld in ["sf", "sg", "rf"] {
            let fld_needle = format!("\" {fld}=\"");
            let hits = leg
                .lines()
                .filter(|l| l.contains("w25snd_dec_field") && l.contains(&fld_needle))
                .count();
            assert_eq!(hits, 2, "w25snd {fld} dec_field sites");
        }
        // Done print strictly after w25st's.
        let w25st = leg.find("w25st done:").unwrap();
        let w25snd = leg.find("w25snd done:").unwrap();
        assert!(w25snd > w25st, "w25snd done print precedes w25st");
    }

    /// Persona call-site ledger + emit-after-check discipline.
    #[test]
    fn persona_call_sites_and_emit_order() {
        let init = read_anchor(INIT_C);
        // Exact call-site counts (the stub definitions live in
        // w25-sendfile-uart.h, one each -- init.c carries calls only).
        assert_eq!(count(&init, "w25_sendfile("), 12, "sendfile call sites");
        assert_eq!(count(&init, "w25_lseek("), 8, "lseek call sites");
        assert_eq!(count(&init, "w25_socketpair("), 2, "socketpair sites");
        assert_eq!(count(&init, "w25_pipe2("), 1, "pipe2 sites");
        assert_eq!(count(&init, "w25_rt_sigaction("), 1, "rt_sigaction sites");
        // Emit-after-check: every stage's verdict assignment
        // precedes its mark flush. Spot-check the abort-path
        // stages verbatim: the `xx_ok =` binding precedes the
        // mark, and the `w25snd fail` line follows the mark.
        for stage in ["pw", "mnt", "mkf", "pip"] {
            let ok_at = init
                .find(&format!("{stage}_ok ="))
                .unwrap_or_else(|| panic!("missing {stage}_ok"));
            let tail = &init[ok_at..];
            let mark_at = tail
                .find(&format!("w25snd {stage} "))
                .unwrap_or_else(|| panic!("missing w25snd {stage} mark"));
            let fail_at = tail
                .find(&format!("w25snd {stage} fail"))
                .unwrap_or_else(|| panic!("missing w25snd {stage} fail"));
            assert!(
                mark_at < fail_at,
                "{stage}: counted mark does not precede fail line"
            );
        }
        // Door header: the stub definitions live here, one per
        // door, over the real x86_64 syscall numbers.
        let uart = read_anchor(UART_H);
        for needle in [
            "w25_sendfile(",
            "w25_lseek(",
            "w25_socketpair(",
            "w25_pipe2(",
            "w25_rt_sigaction(",
            "W25_SIGPIPE",
            "W25_EPIPE",
            "W25_ESPIPE",
        ] {
            assert!(uart.contains(needle), "uart.h missing {needle}");
        }
        // The persona ledger emits the census fields verbatim.
        assert!(init.contains("w25snd cnt sf="), "cnt sf field emit missing");
        assert!(init.contains(" sg="), "cnt sg field emit missing");
        assert!(init.contains(" rf="), "cnt rf field emit missing");
    }

    /// stage_span dual-sha graft: armed cell + recorded shas
    /// all re-derived byte-exact (evidence
    /// elf-remeasure.txt).
    #[test]
    fn stage_span_dual_sha_honest() {
        let loader = read_anchor(LOADER_RS);
        for needle in [
            "base: 3840",
            "limit: 4096", /* heal (integrator, w25-sched-affinity union tip): armed literal superseded 4080 -> 4081 at the sched-affinity FEATURED re-measure (176 PT_LOAD 149+16+11 = demand 193, sha 053fb5a0 on the merged tree) */
            /* heal (integrator, corr-w25-statx union tip): armed literal superseded 4081 -> 4083 at the copy-file-range FEATURED re-measure (178 PT_LOAD 150+17+11 = demand 195, sha 22c154eb on the merged tree) */ /* heal (integrator, w25-membarrier union tip): armed literal superseded 4083 -> 4085 at the membarrier FEATURED re-measure (180 PT_LOAD 152+17+11 = demand 197, sha 2ca05d26 on the merged tree) */ /* heal (integrator, w25-handle-at union tip): armed literal superseded 4085 -> 4087 at the w25ha FEATURED re-measure (182 PT_LOAD 154+17+11 = demand 199, sha f780087f on the merged tree) */ /* heal (integrator, w25-rseq union): armed literal superseded 4087 -> 4088 at the w25-rseq FEATURED re-measure (183 PT_LOAD 155+17+11 = demand 200, sha e8b3843e.. on the merged tree) */
            "Re-aim (w25-sendfile union, FEATURED re-measure)",
            "4f546157a5d39a087d69e290116dd8101ffb85a274c8a9827b6333c7a1a6a90e",
            "94bfbd8f2d82fb8b7b15ed757ac25fa9b26ecb009780b8255beb7996f0e340cb",
        ] {
            assert!(loader.contains(needle), "loader.rs missing {needle}"); /* heal (w25-heal-mechanical, AMBIENT_RED L1428): limit: 4088->limit: 4096 -- armed literal superseded by the live 3840..4096 repartition */
        }
        let meas = read_anchor("kernel/logs/rev-w25-sendfile/elf-remeasure.txt");
        for needle in [
            "4f546157a5d39a087d69e290116dd8101ffb85a274c8a9827b6333c7a1a6a90e", // lane tip
            "94bfbd8f2d82fb8b7b15ed757ac25fa9b26ecb009780b8255beb7996f0e340cb", // merged tip
            "088a0fa90488fbcfd1c42e7ec35a5c8d7bd2ebe6d66f58fc2d8b2d0b09e38c91", // merge base
            "173",
            "175",
            "172",
            "190",
            "192",
            "189",
        ] {
            assert!(meas.contains(needle), "elf-remeasure missing {needle}");
        }
    }

    /// The sidecar's HOST-PROBE block + this review's own
    /// re-execution evidence (14 doors field-identical).
    #[test]
    fn host_probe_verdicts() {
        let sidecar = read_anchor(SIDECAR);
        for needle in [
            "HOST-PROBE",
            "file->pipe NULL rc=8192",
            "-EAGAIN",
            "-ESPIPE",
            "-EPIPE",
            "-EBADF",
            "-EFAULT",
        ] {
            assert!(sidecar.contains(needle), "sidecar missing {needle}");
        }
        let probe = read_anchor("kernel/logs/rev-w25-sendfile/host-probe.txt");
        for needle in [
            "sfp NULL rc=8192",
            "offv=2100 pos=0",
            "sfs sock rc=8192",
            "prt eof-short rc=2048",
            "eag full rc=-1 errno=11",
            "esp &off pipe-in rc=-1 errno=29",
            "epi closed-peer rc=-1 errno=32",
            "ebd fd42 rc=-1 errno=9",
            "eft badptr rc=-1 errno=14",
        ] {
            assert!(probe.contains(needle), "host probe missing {needle}");
        }
    }

    /// Persona + pack rebuild evidence: init ELF sha exact,
    /// cpio nondeterminism disclosed-and-confirmed.
    #[test]
    fn persona_pack_rebuild_evidence() {
        let pack = read_anchor(PACK_SH);
        for needle in [
            "-static -nostdlib",
            "VERIDIAN-W25SN-IMG",
            "mke2fs",
            "070701",
        ] {
            assert!(pack.contains(needle), "pack script missing {needle}");
        }
        let rerun = read_anchor("kernel/logs/rev-w25-sendfile/pack-rerun.txt");
        for needle in [
            "4651f09ff04d43f7224fad7e9b632d17d57f19c8cc1086e74dc13963bbbaba48",
            "6418383a6320c64a90b3337fdc0376b3c5b2ce1b6ec43f477d8bcad734a42d46",
            "220ab35620f28944a34c7372484e84857785696fbb3b7939a6b977f5ad295e9f",
        ] {
            assert!(rerun.contains(needle), "pack-rerun missing {needle}");
        }
    }

    /// The w18 window: the lane's own eft probe is the only
    /// nr=40 source in THIS run, byte-exact.
    #[test]
    fn w18_window_consistent() {
        let text = read_anchor(LOG);
        for needle in [
            "w18 new nr=40 ip=0x401f49 di=0x6 si=0x3 dx=0xdeadb000 r10=0x40",
            "w18 live nr=40 ip=0x401f49 di=0x6 si=0x3 dx=0xdeadb000 ax=0xffffffffffffffda hits=2",
            "w18 nr=40 seen=1 done=0 err=0",
        ] {
            assert!(text.contains(needle), "w18 window missing {needle}");
        }
        // The eft call site arguments match the trace.
        let init = read_anchor(INIT_C);
        assert!(
            init.contains("w25_sendfile(pfd[1], (int)sfd, (long *)0xdeadb000, 64)"),
            "eft call site drifted"
        );
    }

    /// Lane bookkeeping intact on the merged tree.
    #[test]
    fn lane_bookkeeping_intact() {
        let tracker = read_anchor(TRACKER);
        assert!(tracker.contains("| w25-sendfile |"), "TRACK-U row missing");
        let lib = read_anchor(LIB);
        assert!(lib.contains("\"r_w25_sendfile\""), "MODS admit missing");
        assert!(lib.contains("\"| w25-sendfile |\""), "ROWS admit missing");
        assert!(lib.contains("pub mod r_w25_sendfile;"), "END decl missing");
        let gi = read_anchor(GITIGNORE);
        for neg in [
            "!kernel/logs/w25-sendfile/**/*.log",
            "!kernel/logs/w25-sendfile/**/*.txt",
        ] {
            assert!(gi.contains(neg), "gitignore missing {neg}");
        }
        assert!(anchor_path(SIDECAR).exists(), "lane sidecar missing");
        for path in [LANE_DOC, SIDECAR, INIT_C, UART_H, PACK_SH, IMPL_PIN] {
            assert!(read_anchor(path).is_ascii(), "non-ASCII in {path}");
        }
        assert!(successor_admits("pub mod r_w25_sendfile;"));
        assert!(successor_admits("| w25-sendfile |"));
        let pin = read_anchor(IMPL_PIN);
        assert_eq!(count(&pin, "#[test]"), 8, "impl pin test count drifted");
    }

    /// F-W25SND-REV-4 (nn, CLOSED integrator-side): the merge's
    /// .gitignore splice dropped corr-w25-statfs's negations;
    /// heal 7fcb5faa6 restored them verbatim. Verified at tip.
    #[test]
    fn integrator_heal_gitignore_restored() {
        let gi = read_anchor(GITIGNORE);
        for neg in [
            "!kernel/logs/corr-w25-statfs/**/*.log",
            "!kernel/logs/corr-w25-statfs/**/*.txt",
            "!kernel/logs/w25-sendfile/**/*.log",
            "!kernel/logs/w25-sendfile/**/*.txt",
        ] {
            assert!(gi.contains(neg), "gitignore missing {neg}");
        }
    }

    /// The paired suite records this review produced: base leg
    /// at merge P1 `58a78787d`, head leg on this tree, comm
    /// head-only.
    #[test]
    fn suite_records_hold() {
        let base = read_anchor("kernel/logs/rev-w25-sendfile/base-failed.txt");
        let head = read_anchor("kernel/logs/rev-w25-sendfile/head-failed.txt");
        assert!(!base.trim().is_empty(), "base FAILED list empty");
        // The lane's own impl module is green at head.
        assert!(
            !head.lines().any(|l| l.starts_with("r_w25_sendfile")),
            "impl pin module red at head"
        );
        // This review's green pins pass at head; the defect
        // pins are the expected-red set.
        for defect in [
            "defect_n_w25snd_rev1_first_claim_overstated",
            "defect_n_w25snd_rev2_wire_damage_underdisclosed",
            "defect_n_w25snd_rev3_foreign_zero_overclaim",
        ] {
            assert!(
                head.lines().any(|l| l.contains(defect)),
                "defect pin {defect} not expected-red at head"
            );
        }
        let comm = read_anchor("kernel/logs/rev-w25-sendfile/suite-comm.txt");
        assert!(comm.contains("HEAD-ONLY"), "comm missing head-only section");
    }

    /// This lane's own surfaces: review doc + rev sidecar +
    /// evidence dir exist; the doc holds verdict + findings.
    #[test]
    fn review_surfaces_present() {
        let doc = read_anchor(REVIEW_DOC);
        for needle in [
            "REVISE",
            "F-W25SND-REV-1",
            "F-W25SND-REV-2",
            "F-W25SND-REV-3",
            "F-W25SND-REV-4",
            "d051faa9a",
        ] {
            assert!(doc.contains(needle), "review doc missing {needle}");
        }
        assert!(anchor_path(REV_SIDECAR).exists());
        let gi = read_anchor(GITIGNORE);
        for neg in [
            "!kernel/logs/rev-w25-sendfile/**/*.log",
            "!kernel/logs/rev-w25-sendfile/**/*.txt",
        ] {
            assert!(gi.contains(neg), "gitignore missing {neg}");
        }
        for ev in [
            "base-suite.log",
            "head-suite.log",
            "base-failed.txt",
            "head-failed.txt",
            "suite-comm.txt",
            "elf-remeasure.txt",
            "host-probe.txt",
            "pack-rerun.txt",
            "wire-slices.txt",
            "call-sites.txt",
            "foreign-census.txt",
            "scope.diffstat",
        ] {
            let p = format!("kernel/logs/rev-w25-sendfile/{ev}");
            assert!(anchor_path(&p).exists(), "evidence missing {p}");
        }
    }

    /// This review's own bookkeeping: END row, sorted MODS
    /// admit, pair-adjacent ROWS admit, END decl, US-ASCII.
    #[test]
    fn rev_bookkeeping() {
        let lib = read_anchor(LIB);
        let pos = |n: &str| lib.find(n).unwrap_or_else(|| panic!("lib.rs missing {n}"));
        assert!(
            pos("\"r_rev_w25_seccomp\"") < pos("\"r_rev_w25_sendfile\"")
                && pos("\"r_rev_w25_sendfile\"") < pos("\"r_rev_w25_signal_delivery\""),
            "rev MODS admit not sorted"
        );
        assert!(
            pos("\"| w25-sendfile |\"") < pos("\"| w25-sendfile-rev |\""),
            "rev ROWS admit not pair-adjacent"
        );
        assert!(lib.contains("pub mod r_rev_w25_sendfile;"));
        assert!(successor_admits("pub mod r_rev_w25_sendfile;"));
        let tracker = read_anchor(TRACKER);
        assert!(tracker.contains("| w25-sendfile-rev |"));
        let this = read_anchor("kernel/tests/r01a-host/src/r_rev_w25_sendfile.rs");
        assert!(this.is_ascii(), "non-ASCII in rev pin file");
    }

    // ---- defect pins: assert the FIXED state (expected-red
    // until a corr lane or integrator graft lands) ----

    /// F-W25SND-REV-1 (nn): the doc + TRACK-U row assert flatly
    /// "sendfile(40) was never called anywhere in the tree" --
    /// falsified: three committed carrier logs record busybox
    /// nr=40 calls at runtime (w24-hvc0-input :87838 + live
    /// hits=4; w25-file-mmap :655138; w25-fileio-persist
    /// :616888). The true claim is first-as-measured-object.
    /// FIXED: the surfaces name the busybox-runtime precedent.
    #[test]
    fn defect_n_w25snd_rev1_first_claim_overstated() {
        // Premise: the prior committed logs hold nr=40 hits.
        let hvc0 = read_anchor(PRIOR_HVC0);
        assert!(
            hvc0.contains("w18 new nr=40 ip=0x483a03"),
            "F-1 premise gone: w24-hvc0-input nr=40 missing"
        );
        let mmap = read_anchor(PRIOR_MMAP);
        assert!(
            mmap.contains("w18 new nr=40 ip=0x483a03"),
            "F-1 premise gone: w25-file-mmap nr=40 missing"
        );
        let fp = read_anchor(PRIOR_FP);
        assert!(
            fp.contains("w18 new nr=40 ip=0x483a03"),
            "F-1 premise gone: w25-fileio-persist nr=40 missing"
        );
        // FIXED: the doc + row qualify the first claim to the
        // measured object and name the busybox precedent.
        let doc = read_anchor(LANE_DOC);
        assert!(
            doc.contains("busybox"),
            "F-W25SND-REV-1 unhealed: doc still omits the busybox runtime precedent"
        );
        let tracker = read_anchor(TRACKER);
        let row = tracker
            .lines()
            .find(|l| l.contains("| w25-sendfile |"))
            .expect("TRACK-U row missing");
        assert!(
            row.contains("busybox"),
            "F-W25SND-REV-1 unhealed: TRACK-U row still omits the busybox runtime precedent"
        );
    }

    /// F-W25SND-REV-2 (nn): the sidecar's WIRE DAMAGE block
    /// records "one of the two w25snz hush marks" garbled --
    /// three w25snz marks exist and two are garbled; :43301
    /// (`?veridian-ldd guest:e w25scnz phrintko-mut e rc=w1`,
    /// the printk-mute mark) is omitted from the disclosure
    /// and from the VERBATIM WIRE block. Harmless (uncounted
    /// prefix, no census arm matches, verdict unaffected) but
    /// under-disclosed. FIXED: the sidecar names :43301.
    #[test]
    fn defect_n_w25snd_rev2_wire_damage_underdisclosed() {
        // Premise: the garbled printk-mute mark is on the wire.
        let text = read_anchor(LOG);
        assert!(
            text.contains("?veridian-ldd guest:e w25scnz phrintko-mut e rc=w1"),
            "F-2 premise gone: :43301 garble missing"
        );
        assert!(
            text.contains("ve1ridian-ldd guest: w25snz echo-off rc=0"),
            "F-2 premise gone: :44495 garble missing"
        );
        assert!(
            text.contains("veridian-ldd guest: w25snz mounts=0"),
            "F-2 premise gone: :45537 clean mark missing"
        );
        // FIXED: the sidecar names all three hush marks (the
        // :43301 offset must appear).
        let sidecar = read_anchor(SIDECAR);
        assert!(
            sidecar.contains(":43301"),
            "F-W25SND-REV-2 unhealed: sidecar still omits the :43301 printk-mute garble"
        );
    }

    /// F-W25SND-REV-3 (nn): the sidecar's foreign-census
    /// "lines zeroed" list names w25fs and w25vl, whose done
    /// lines carry a non-zero `img=1` (this lane's own staged
    /// disk.img observed by their tallies). FIXED: the sweep
    /// scopes to mark counters or names the img=1 nuance.
    #[test]
    fn defect_n_w25snd_rev3_foreign_zero_overclaim() {
        // Premise: the named census lines carry img=1.
        let text = read_anchor(LOG);
        let fs = text
            .lines()
            .find(|l| l.contains("w25fs done:"))
            .expect("w25fs done missing");
        assert!(fs.contains("img=1"), "F-3 premise gone: w25fs img flag");
        let vl = text
            .lines()
            .find(|l| l.contains("w25vl done:"))
            .expect("w25vl done missing");
        assert!(vl.contains("img=1"), "F-3 premise gone: w25vl img flag");
        // FIXED: the sidecar's foreign sweep names the img=1
        // nuance (mark counters zero, image-present flag set).
        let sidecar = read_anchor(SIDECAR);
        assert!(
            sidecar.contains("img=1"),
            "F-W25SND-REV-3 unhealed: sidecar still omits the img=1 nuance"
        );
    }
}
