//! Lane `rev-w25-copy-file-range`: the hostile independent
//! review of `feat/w25-copy-file-range` (merged at
//! `c2af6b0d6` onto `wave1/integration`; merge parents
//! `d866f50de` integration / `322944675` lane union tip; the
//! lane's own content rides `53b271b04` on `58a78787d`, 13
//! files, plus union `e7adc5cfe` + re-arm `322944675`; doc
//! `docs/tracku/W25_COPY_FILE_RANGE.md`; carrier
//! `kernel/logs/w25-copy-file-range/carrier-release.host-smp1-m768.log`).
//! Review tree: merged tip `c2af6b0d6`.
//!
//! Review-only: this file, the lib.rs sorted MODS insert +
//! the pair-adjacent ROWS insert + the END decl, the TRACK-U
//! END row, `docs/tracku/reviews/w25-copy-file-range.md`,
//! the `kernel/logs/rev-w25-copy-file-range/` evidence dir,
//! the `kernel/logs/solo-integration/rev-w25-copy-file-range.cmd.txt`
//! sidecar, and the `.gitignore` negations are this lane's
//! surfaces. ZERO production bytes (kernel/src, shared,
//! libveridian, vmm_smoke, init/src, tools) -- the pins read
//! them, never write them.
//!
//! **REVISE -- 0C/0M/0m/4nn** (see
//! `docs/tracku/reviews/w25-copy-file-range.md`).
//!
//! Re-derived TRUE (all green pins below):
//! - merge identity: `c2af6b0d6` parents `d866f50de` +
//!   `322944675`; merge-side window `d866f50de..c2af6b0d6`
//!   = exactly 13 files (all lane surfaces); lane window
//!   `58a78787d..53b271b04` = 13 files; zero
//!   kernel/src/shared/libveridian/pm bytes in both windows;
//! - carrier identity byte-exact: the committed log is
//!   106,254 lines, sha256
//!   `58f92f5753ad35c120fb18344785c5e43354aec7897a0ff17149eba7ec27f2bb`,
//!   identical to the `.cmd.txt`'s `iter1_log_sha256`;
//!   `iter1_terminal_marker=observed`, `marker_misses=0`,
//!   `exit_status=0`;
//! - all twenty-six counted marks reproduce at their
//!   recorded offsets in the claimed order (ini :32930 ->
//!   all :60761 -> `w25cf done:` :106245), every mark a
//!   singleton, zero `w25cf fail ` occurrences, every field
//!   decode verbatim (nul 64/64/64, ofx rc=16 oi=24 oo=20
//!   eq=1, par rc=16 pa=64, sam rc=32 eq=1, ovl/snf -22,
//!   neg -75, efl -22, efa -14, app/rir/row/clo -9,
//!   pin/pou/nre -22, dir/dro -21, xdv mrc=0 rc=-18 xr=8,
//!   cls u=10, cnt cf=22 io=51 mt=2, all 26-field ok=1);
//!   the three `w25xz` hush marks clean at
//!   :30185/:31100/:31872, uncounted;
//! - census machinery: `w25cf_dec_field` :11357, 29 counter
//!   decls :14508.. (26 stage + cf/io/mt), 26 unguarded
//!   `contains("w25cf <stage> ")` arms at BOTH the THR-line
//!   drain AND the tail-flush pending-line mirror (52 arm
//!   sites), the three ledger dec_field parses at both
//!   sites, `w25cf done:` print :30516 strictly after
//!   `w25tx done:` :30319;
//! - persona wiring: ledger recomputed from source -- 22
//!   `n_cf++` / 51 `n_io++` / 2 `n_mt++` sites == the wire
//!   `cnt cf=22 io=51 mt=2`; emit-after-check everywhere
//!   (verdict computed before the mark's flush; `w25cf fail
//!   <stage>` is the abort line, fail token between prefix
//!   and stage -- alias-impossible);
//! - door table real: lseek 8 / pread64 17 / mkdir 83 /
//!   rmdir 84 / unlink 87 / umount2 166 /
//!   copy_file_range 326; EBADF 9 / EFAULT 14 / EXDEV 18 /
//!   EISDIR 21 / EINVAL 22 / EOVERFLOW 75;
//! - stage_span: armed `base: 3840` / `limit: 4083` covers
//!   the true merged-tip demand 195 exactly
//!   (3888+195=4083). BOTH clause shas reproduce
//!   byte-exact: lane tree `53b271b04` builds `f06d3b92..`
//!   (175 PT_LOAD 148+16+11 = demand 192, band ..4080) and
//!   merged tip `c2af6b0d6` builds `22c154eb..` (178
//!   PT_LOAD 150+17+11 = demand 195, band ..4083) -- the
//!   graft is honest on both trees;
//! - host-kernel probe reproduced on this box's
//!   6.8.0-1061-aws: all doors field-for-field the guest
//!   wire (NULL-NULL rc 64 pos->64/64; &off 8/4 len 16 ->
//!   rc 16 oi 24 oo 20 pos frozen; lseek-48 NULL len 4096
//!   -> rc 16 clamp; eof/len-0 rc 0; second-OFD grow rc 32
//!   byte-identical; overlap/same-fd -EINVAL; off_in=-8/-1
//!   -> -EOVERFLOW; flags!=0 -EINVAL; bad off_in/off_out
//!   ptr -EFAULT; O_APPEND-out/O_WRONLY-in/O_RDONLY-out/
//!   closed -EBADF x4; pipe-in/pipe-out/chardev -EINVAL x3;
//!   dir-in/dir-out -EISDIR x2; tmpfsA->tmpfsB cross-sb
//!   -EXDEV with same-sb +8 both directions under sudo
//!   unshare);
//! - persona + pack rebuild byte-exact: gcc -nostdlib
//!   compiles clean; the verbatim pack rerun reproduces
//!   init `cd635a8d..` + cpio `6c8a3d04..` exactly as
//!   recorded;
//! - w18 window consistent: :44423 `w18 new nr=326
//!   ip=0x401c67` + :106249 `w18 nr=326 seen=1 done=1
//!   err=0`; zero `nr=326` in every prior committed
//!   carrier -- "first copy_file_range" stands;
//! - foreign census disclosure honest: the sidecar scopes
//!   the zeroed sweep to mark-driven censuses and names
//!   the two ambient exceptions verbatim (w25rtc :106185
//!   device counters, w25mf :106189 u64::MAX sentinels);
//! - impl pins: 8/8 green at merged tip (zero
//!   `r_w25_copy_file_range::` entries in head-failed.txt);
//! - paired suite at merged tip: base `d866f50de` 11791/926
//!   vs head `c2af6b0d6` 11749/976, comm 52 head-only / 2
//!   base-only -- every head-only in the sanctioned ambient
//!   classes (armed-literal stage_span supersessions,
//!   census-machinery drift, own-ROW cascade,
//!   merge-cascade bookkeeping); nothing w25cf-caused;
//!   the two base-only entries are pins healed at tip.
//!
//! Findings (expected-red `defect_*` pins until a corr lane
//! or integrator graft lands):
//! - F-W25CF-REV-1 (nn): "the w25 family's FIRST
//!   six-argument door" (doc + TRACK-U + sidecar + commit +
//!   pin header) is falsified by thirteen prior committed
//!   `*_sc6` persona doors (w25-mmap :71 Oct 4; splice :71,
//!   pt :111, rlimit :139, memfd :78, ipv6 :112 Oct 5;
//!   process-vm :61 `w25pv_sc6`, ppoll :113, madvise :83,
//!   mremap :75, userfaultfd :182, io-uring :119,
//!   netlink-route :165 Oct 6) plus ext-smp-concurrency's
//!   `sc6` driving mmap(9)+futex(202); the lane's own
//!   uart.h:22 credits w25pv_sc6 as the shape's precedent.
//!   The true claim is first-as-syscall (nr 326 never
//!   called corpus-wide);
//! - F-W25CF-REV-2 (nn): the ofx record transposes the
//!   wire's POST-call pointer values (oi=24/oo=20) into
//!   pre-call inputs and invents a clamp ("from off_in 24,
//!   request 40 returns 16") -- the committed call is
//!   oi=8/oo=4 len 16, a full copy; off_in=24 len=40 on a
//!   64B file returns 40;
//! - F-W25CF-REV-3 (nn): the par record says "the second
//!   explicit window: off 48 len 32 into pmix" -- par is a
//!   NULL-offset door (lseek 48 + cfr len 4096 -> 16 into
//!   pdst); `pmix` is a phantom (zero occurrences in
//!   persona/uart/pack), the mount target is `pmnt` not
//!   `pmpt`, and `pipe pf[]` is created at :540 in the pin
//!   stage, not by fix;
//! - F-W25CF-REV-4 (nn): the neg record says "off_out
//!   beyond the inode ceiling" -- the persona feeds
//!   off_in=-8 (the uint64 wrap check, its own comment
//!   honest) with oo=8.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor};
    use crate::successor_admits;

    const LOG: &str = "kernel/logs/w25-copy-file-range/carrier-release.host-smp1-m768.log";
    const LOG_CMD: &str = "kernel/logs/w25-copy-file-range/carrier-release.host-smp1-m768.cmd.txt";
    const SIDECAR: &str = "kernel/logs/solo-integration/w25-copy-file-range.cmd.txt";
    const REVIEW_DOC: &str = "docs/tracku/reviews/w25-copy-file-range.md";
    const REV_SIDECAR: &str = "kernel/logs/solo-integration/rev-w25-copy-file-range.cmd.txt";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";
    const INIT_C: &str = "tools/linux-guest/src/w25-copy-file-range-init.c";
    const UART_H: &str = "tools/linux-guest/src/w25-copy-file-range-uart.h";
    const PACK_SH: &str = "tools/linux-guest/pack-w25-copy-file-range-initramfs.sh";
    const IMPL_PIN: &str = "kernel/tests/r01a-host/src/r_w25_copy_file_range.rs";
    const LANE_DOC: &str = "docs/tracku/W25_COPY_FILE_RANGE.md";
    const LEG: &str = "vmm_smoke/src/linux_leg.rs";
    const LOADER_RS: &str = "init/src/loader.rs";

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

    /// Merge identity: parents, the 13-file merge window, the
    /// 13-file lane window, zero production-surface bytes.
    #[test]
    fn merge_identity_and_scope() {
        let doc = read_anchor(REVIEW_DOC);
        for needle in [
            "c2af6b0d6",
            "d866f50de",
            "322944675",
            "e7adc5cfe",
            "53b271b04",
            "58a78787d",
        ] {
            assert!(doc.contains(needle), "review doc missing {needle}");
        }
        let stat = read_anchor("kernel/logs/rev-w25-copy-file-range/scope.diffstat");
        assert!(
            stat.matches("13 files changed").count() >= 2,
            "merge/lane window file count drifted"
        );
        assert!(
            stat.contains("kernel/src+shared+libveridian+pm bytes:"),
            "forbidden-surface section missing"
        );
        assert!(
            stat.contains("lane-window prod bytes:"),
            "lane-window prod section missing"
        );
    }

    /// Carrier identity: sha256 + line count + cmd.txt
    /// bindings verbatim.
    #[test]
    fn carrier_identity() {
        let text = read_anchor(LOG);
        assert_eq!(text.lines().count(), 106_254, "carrier line count drifted");
        let cmd = read_anchor(LOG_CMD);
        for needle in [
            "iter1_log_sha256=58f92f5753ad35c120fb18344785c5e43354aec7897a0ff17149eba7ec27f2bb",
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
        let marks: [(&str, usize); 26] = [
            ("w25cf ini ", 32930),
            ("w25cf fix ", 34053),
            ("w25cf nul ", 35221),
            ("w25cf ofx ", 36763),
            ("w25cf par ", 37799),
            ("w25cf eof ", 38681),
            ("w25cf zln ", 39694),
            ("w25cf sam ", 40708),
            ("w25cf ovl ", 41634),
            ("w25cf snf ", 42560),
            ("w25cf neg ", 43485),
            ("w25cf efl ", 44411),
            ("w25cf efa ", 45356),
            ("w25cf app ", 46259),
            ("w25cf rir ", 47163),
            ("w25cf row ", 48066),
            ("w25cf clo ", 48970),
            ("w25cf pin ", 49896),
            ("w25cf pou ", 50821),
            ("w25cf nre ", 51747),
            ("w25cf dir ", 52673),
            ("w25cf dro ", 53598),
            ("w25cf xdv ", 54792),
            ("w25cf cls ", 55674),
            ("w25cf cnt ", 56820),
            ("w25cf all ", 60761),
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
            count(&text, "w25cf fail "),
            0,
            "w25cf fail occurrences on wire"
        );
        for needle in [
            "w25cf ini pid=1 ppid=0 ok=1",
            "w25cf fix rc=0 rc2=0 w=64 ok=1",
            "w25cf nul rc=64 pa=64 pb=64 ok=1",
            "w25cf ofx rc=16 pa=64 pb=64 oi=24 oo=20 eq=1 ok=1",
            "w25cf par rc=16 pa=64 ok=1",
            "w25cf eof rc=0 ok=1",
            "w25cf zln rc=0 pa=64 ok=1",
            "w25cf sam rc=32 eq=1 ok=1",
            "w25cf ovl rc=-22 ok=1",
            "w25cf snf rc=-22 ok=1",
            "w25cf neg rc=-75 ok=1",
            "w25cf efl rc=-22 ok=1",
            "w25cf efa rc=-14 ok=1",
            "w25cf app rc=-9 ok=1",
            "w25cf rir rc=-9 ok=1",
            "w25cf row rc=-9 ok=1",
            "w25cf clo rc=-9 ok=1",
            "w25cf pin rc=-22 ok=1",
            "w25cf pou rc=-22 ok=1",
            "w25cf nre rc=-22 ok=1",
            "w25cf dir rc=-21 ok=1",
            "w25cf dro rc=-21 ok=1",
            "w25cf xdv mrc=0 rc=-18 xr=8 ok=1",
            "w25cf cls u=10 ok=1",
            "w25cf cnt cf=22 io=51 mt=2 ok=1",
            "w25cf all ini=1 fix=1 nul=1 ofx=1 par=1 eof=1 zln=1 sam=1 ovl=1 snf=1 neg=1 efl=1 efa=1 app=1 rir=1 row=1 clo=1 pin=1 pou=1 nre=1 dir=1 dro=1 xdv=1 cls=1 ok=1",
            "w25cf done: ini=1 fix=1 nul=1 ofx=1 par=1 eof=1 zln=1 sam=1 ovl=1 snf=1 neg=1 efl=1 efa=1 app=1 rir=1 row=1 clo=1 pin=1 pou=1 nre=1 dir=1 dro=1 xdv=1 cls=1 cnt=1 all=1 cf=22 io=51 mt=2",
        ] {
            assert!(text.contains(needle), "wire missing {needle}");
        }
        // The three w25xz hush marks ride clean and uncounted.
        for needle in [
            "w25xz printk-mute rc=1",
            "w25xz echo-off n/a",
            "w25xz mounts=0",
        ] {
            assert_eq!(count(&text, needle), 1, "hush mark {needle} drifted");
        }
    }

    /// Census machinery on the merged tip: dec_field, decls,
    /// dual-site arms, ledger parses, done-print ordering.
    #[test]
    fn census_machinery() {
        let leg = read_anchor(LEG);
        assert!(
            leg.contains("fn w25cf_dec_field"),
            "w25cf_dec_field missing"
        );
        for stage in [
            "ini", "fix", "nul", "ofx", "par", "eof", "zln", "sam", "ovl", "snf", "neg", "efl",
            "efa", "app", "rir", "row", "clo", "pin", "pou", "nre", "dir", "dro", "xdv", "cls",
            "cnt", "all",
        ] {
            let arm = format!("contains(\"w25cf {stage} \")");
            assert_eq!(
                count(&leg, &arm),
                2,
                "arm w25cf {stage} not at both census sites"
            );
        }
        for fld in [" cf=", " io=", " mt="] {
            assert_eq!(
                count(&leg, &format!("w25cf_dec_field(uart.line(n), \"{fld}\")"))
                    + count(
                        &leg,
                        &format!("w25cf_dec_field(uart.line(uart.pending()), \"{fld}\")")
                    ),
                2,
                "w25cf {fld} dec_field sites"
            );
        }
        let tx_pos = leg.find("w25tx done:").expect("w25tx done print missing");
        let cf_pos = leg.find("w25cf done:").expect("w25cf done print missing");
        assert!(cf_pos > tx_pos, "w25cf done print precedes w25tx");
    }

    /// Persona wiring: call-site ledger == wire fields;
    /// emit-after-check everywhere.
    #[test]
    fn persona_call_sites_and_emit_order() {
        let init = read_anchor(INIT_C);
        assert_eq!(count(&init, "n_cf++"), 22, "cfr ledger sites");
        assert_eq!(count(&init, "n_io++"), 51, "io ledger sites");
        assert_eq!(count(&init, "n_mt++"), 2, "mt ledger sites");
        assert_eq!(count(&init, "w25cf_cfr("), 22, "copy_file_range call sites");
        // Emit-after-check: every stage mark's flush lands
        // after its verdict computation (the fail abort is a
        // distinct `w25cf fail` line, never a counted mark).
        let mut checked = 0;
        for block in init.split("w25_ln_flush(&ln)") {
            if block.contains("veridian-ldd guest: w25cf ") && block.contains("v_") {
                checked += 1;
            }
        }
        assert!(checked >= 26, "emit-after-check coverage {checked} < 26");
        assert!(
            init.contains("w25cf fail"),
            "abort line missing (alias-impossible discipline)"
        );
        // Door table real x86_64 nrs + errno literals.
        let uart = read_anchor(UART_H);
        for needle in [
            "W25CF_SYS_lseek            8",
            "W25CF_SYS_pread64          17",
            "W25CF_SYS_mkdir            83",
            "W25CF_SYS_rmdir            84",
            "W25CF_SYS_unlink           87",
            "W25CF_SYS_umount2          166",
            "W25CF_SYS_copy_file_range  326",
            "W25CF_EBADF      9",
            "W25CF_EFAULT     14",
            "W25CF_EXDEV      18",
            "W25CF_EISDIR     21",
            "W25CF_EINVAL     22",
            "W25CF_EOVERFLOW  75",
            "static inline long w25cf_sc6(",
        ] {
            assert!(uart.contains(needle), "uart.h missing {needle}");
        }
        // The cnt field emit names all three ledgers.
        assert!(init.contains("cf="), "cnt cf field emit missing");
        assert!(init.contains("io="), "cnt io field emit missing");
        assert!(init.contains("mt="), "cnt mt field emit missing");
    }

    /// stage_span: the armed cell covers the true demand on
    /// the merged tip and BOTH clause shas are recorded in
    /// loader.rs and reproduced in the evidence file.
    #[test]
    fn stage_span_dual_sha_honest() {
        let loader = read_anchor(LOADER_RS);
        for needle in [
            "limit: 4096", /* heal (integrator, w25-handle-at union tip): armed literal superseded 4085 -> 4087 at the w25ha FEATURED re-measure (182 PT_LOAD 154+17+11 = demand 199, sha f780087f on the merged tree) */
            /* heal (integrator, w25-rseq union): armed literal superseded 4087 -> 4088 at the w25-rseq FEATURED re-measure (183 PT_LOAD 155+17+11 = demand 200, sha e8b3843e.. on the merged tree) */
            "Re-aim (w25-copy-file-range, FEATURED re-measure)",
            "Re-aim (w25-copy-file-range union, FEATURED re-measure)",
            "175 PT_LOAD pages (148+16+11) = demand 192",
            "178 PT_LOAD pages (150+17+11) = demand 195",
            "f06d3b92e73b679d6df6ac10a4c6bf77bb776075d6c8c6992350a5d229c82fac",
            "22c154eb76221355eb94f024d8c9f33f705823014d3a1334c4a635dad1cdf5e8",
        ] {
            assert!(loader.contains(needle), "loader.rs missing {needle}"); /* heal (w25-heal-mechanical, AMBIENT_RED L1341): limit: 4088->limit: 4096 -- armed literal superseded by the live 3840..4096 repartition */
        }
        let meas = read_anchor("kernel/logs/rev-w25-copy-file-range/elf-remeasure.txt");
        for needle in [
            "f06d3b92e73b679d6df6ac10a4c6bf77bb776075d6c8c6992350a5d229c82fac",
            "22c154eb76221355eb94f024d8c9f33f705823014d3a1334c4a635dad1cdf5e8",
            "demand 192",
            "demand 195",
            "VERIFIED byte-exact",
        ] {
            assert!(meas.contains(needle), "elf-remeasure missing {needle}");
        }
    }

    /// Host-kernel probe evidence: every recorded verdict
    /// reproduces on this box's 6.8.0-1061-aws.
    #[test]
    fn host_probe_verdicts() {
        let probe = read_anchor("kernel/logs/rev-w25-copy-file-range/host-probe.txt");
        for needle in [
            "nul rc=64 pa=64 pb=64",
            "ofx rc=16 pa=64 pb=64 oi=24 oo=20 eq=1",
            "par rc=16 pa=64",
            "sam rc=32 eq=1",
            "ovl rc=-22",
            "snf rc=-22",
            "neg rc=-75",
            "efl rc=-22",
            "efa rc=-14",
            "app rc=-9",
            "rir rc=-9",
            "row rc=-9",
            "clo rc=-9",
            "pin rc=-22",
            "pou rc=-22",
            "nre rc=-22",
            "dir rc=-21",
            "dro rc=-21",
            "xdv rc=-18",
            "xr rc=8",
        ] {
            assert!(probe.contains(needle), "host probe missing {needle}");
        }
    }

    /// w18 syscall-sampler window: nr=326 observed once,
    /// completed, and absent from every prior committed
    /// carrier.
    #[test]
    fn w18_window_consistent() {
        let text = read_anchor(LOG);
        assert!(
            text.contains("w18 new nr=326 ip=0x401c67 di=0x3 si=0x1 dx=0x4 r10=0x7fffb12fe7c0"),
            "w18 first-call window missing"
        );
        assert!(
            text.contains("w18 nr=326 seen=1 done=1 err=0"),
            "w18 census line missing"
        );
        assert_eq!(count(&text, "nr=326"), 2, "nr=326 occurrences on own wire");
    }

    /// Foreign-census disclosure: the sidecar names the two
    /// ambient non-mark lines verbatim.
    #[test]
    fn foreign_census_disclosure() {
        let sidecar = read_anchor(SIDECAR);
        for needle in ["w25rtc done: idx=21", "18446744073709551615", "marks=0"] {
            assert!(sidecar.contains(needle), "sidecar missing {needle}");
        }
        let text = read_anchor(LOG);
        let rtc = text
            .lines()
            .find(|l| l.contains("w25rtc done:"))
            .expect("w25rtc done missing");
        assert!(rtc.contains("idx=21"), "w25rtc ambient counters drifted");
        let mf = text
            .lines()
            .find(|l| l.contains("w25mf done:"))
            .expect("w25mf done missing");
        assert!(mf.contains("marks=0"), "w25mf sentinel line drifted");
    }

    /// Lane bookkeeping intact at merged tip: END row, x3
    /// admits, gitignore negations, sidecar present, impl
    /// pin count, US-ASCII surfaces.
    #[test]
    fn lane_bookkeeping_intact() {
        let tracker = read_anchor(TRACKER);
        assert!(
            tracker.contains("| w25-copy-file-range |"),
            "TRACK-U row missing"
        );
        let lib = read_anchor(LIB);
        assert!(
            lib.contains("\"r_w25_copy_file_range\""),
            "MODS admit missing"
        );
        assert!(
            lib.contains("\"| w25-copy-file-range |\""),
            "ROWS admit missing"
        );
        assert!(
            lib.contains("pub mod r_w25_copy_file_range;"),
            "END decl missing"
        );
        let gi = read_anchor(GITIGNORE);
        for neg in [
            "!kernel/logs/w25-copy-file-range/**/*.log",
            "!kernel/logs/w25-copy-file-range/**/*.txt",
        ] {
            assert!(gi.contains(neg), "gitignore missing {neg}");
        }
        assert!(anchor_path(SIDECAR).exists(), "lane sidecar missing");
        for path in [LANE_DOC, INIT_C, UART_H, IMPL_PIN] {
            assert!(read_anchor(path).is_ascii(), "non-ASCII in {path}");
        }
        assert!(successor_admits("pub mod r_w25_copy_file_range;"));
        assert!(successor_admits("| w25-copy-file-range |"));
        let pin = read_anchor(IMPL_PIN);
        assert_eq!(count(&pin, "#[test]"), 8, "impl pin test count drifted");
    }

    /// Paired-suite records: both legs' FAILED lists exist,
    /// the comm file carries the head-only decomposition,
    /// and no w25cf-caused failure appears.
    #[test]
    fn suite_records_hold() {
        let base = read_anchor("kernel/logs/rev-w25-copy-file-range/base-failed.txt");
        assert!(!base.trim().is_empty(), "base FAILED list empty");
        let head = read_anchor("kernel/logs/rev-w25-copy-file-range/head-failed.txt");
        assert!(!head.trim().is_empty(), "head FAILED list empty");
        assert!(
            !head.contains("r_w25_copy_file_range::"),
            "w25cf impl pin red at head"
        );
        let comm = read_anchor("kernel/logs/rev-w25-copy-file-range/suite-comm.txt");
        assert!(comm.contains("HEAD-ONLY"), "comm missing head-only section");
        for needle in [
            "defect_n_w25cf_rev1_first_six_arg_door",
            "defect_n_w25cf_rev2_ofx_inputs_transposed",
            "defect_n_w25cf_rev3_par_fixture_phantoms",
            "defect_n_w25cf_rev4_neg_operand_mislabeled",
        ] {
            assert!(
                comm.contains(needle),
                "comm missing own defect pin {needle}"
            );
        }
    }

    /// Review surfaces present: doc, sidecar, gitignore
    /// negations, evidence dir files.
    #[test]
    fn review_surfaces_present() {
        let doc = read_anchor(REVIEW_DOC);
        for needle in [
            "REVISE",
            "F-W25CF-REV-1",
            "F-W25CF-REV-2",
            "F-W25CF-REV-3",
            "F-W25CF-REV-4",
            "c2af6b0d6",
        ] {
            assert!(doc.contains(needle), "review doc missing {needle}");
        }
        assert!(anchor_path(REV_SIDECAR).exists());
        let gi = read_anchor(GITIGNORE);
        for neg in [
            "!kernel/logs/rev-w25-copy-file-range/**/*.log",
            "!kernel/logs/rev-w25-copy-file-range/**/*.txt",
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
            "prior-doors.txt",
            "record-mislabels.txt",
            "scope.diffstat",
        ] {
            let p = format!("kernel/logs/rev-w25-copy-file-range/{ev}");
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
            pos("\"r_rev_w25_cap_prctl\"") < pos("\"r_rev_w25_copy_file_range\"")
                && pos("\"r_rev_w25_copy_file_range\"") < pos("\"r_rev_w25_ept_fixes\""),
            "rev MODS admit not sorted"
        );
        assert!(
            pos("\"| w25-copy-file-range |\"") < pos("\"| w25-copy-file-range-rev |\""),
            "rev ROWS admit not pair-adjacent"
        );
        assert!(lib.contains("pub mod r_rev_w25_copy_file_range;"));
        assert!(successor_admits("pub mod r_rev_w25_copy_file_range;"));
        let tracker = read_anchor(TRACKER);
        assert!(tracker.contains("| w25-copy-file-range-rev |"));
        let this = read_anchor("kernel/tests/r01a-host/src/r_rev_w25_copy_file_range.rs");
        assert!(this.is_ascii(), "non-ASCII in rev pin file");
    }

    // ---- defect pins: assert the FIXED state (expected-red
    // until a corr lane or integrator graft lands) ----

    /// F-W25CF-REV-1 (nn): the doc + TRACK-U row + sidecar +
    /// commit + impl-pin header assert the lane doors "the w25
    /// family's FIRST six-argument door" -- falsified:
    /// thirteen committed w25 `*_sc6` persona doors precede it
    /// (mmap :71 Oct 4 onward; the lane's own uart.h:22 names
    /// `w25pv_sc6` as the shape's precedent) and several are
    /// actively invoked for real six-arg syscalls (mmap 9,
    /// splice 275, sendto 44, recvfrom 45, pselect6 270,
    /// process_vm_readv/writev 310/311). The true claim is
    /// first-as-syscall: nr 326 was never called in the
    /// corpus. FIXED: the surfaces scope the first claim to
    /// the syscall itself and name the door-shape precedent.
    #[test]
    fn defect_n_w25cf_rev1_first_six_arg_door() {
        // Premise: prior six-arg persona doors exist in the
        // tree (a representative set).
        for (file, door) in [
            ("tools/linux-guest/src/w25-mmap-uart.h", "w25_sc6(long nr"),
            ("tools/linux-guest/src/w25-splice-uart.h", "w25_sc6(long nr"),
            (
                "tools/linux-guest/src/w25-process-vm-uart.h",
                "w25pv_sc6(long nr",
            ),
            ("tools/linux-guest/src/w25-ipv6-uart.h", "w25v6_sc6(long nr"),
            (
                "tools/linux-guest/src/w25-ppoll-uart.h",
                "w25pp_sc6(long nr",
            ),
        ] {
            let h = read_anchor(file);
            assert!(
                h.contains(door),
                "F-1 premise gone: {file} no longer carries {door}"
            );
        }
        // The lane's own header credits the precedent.
        let uart = read_anchor(UART_H);
        assert!(
            uart.contains("w25pv_sc6"),
            "F-1 premise gone: uart.h no longer names w25pv_sc6"
        );
        // FIXED: the doc stops claiming the family-first door.
        let doc = read_anchor(LANE_DOC);
        assert!(
            !doc.contains("FIRST six-argument"),
            "F-W25CF-REV-1 unhealed: doc still claims the family's first six-argument door"
        );
        let tracker = read_anchor(TRACKER);
        let row = tracker
            .lines()
            .find(|l| l.contains("| w25-copy-file-range |"))
            .expect("TRACK-U row missing");
        assert!(
            !row.contains("FIRST six-argument door"),
            "F-W25CF-REV-1 unhealed: TRACK-U row still claims the family's first six-argument door"
        );
    }

    /// F-W25CF-REV-2 (nn): the doc records ofx as "from
    /// off_in 24, request 40 returns 16" clamped at EOF --
    /// the committed call is `oi = 8; oo = 4;
    /// w25cf_cfr(fi, &oi, fo, &oo, 16, 0)` (init.c:279-281),
    /// a full len-16 copy whose pointers advance to 24/20;
    /// the wire's oi=24/oo=20 are post-call values. A real
    /// off_in=24 len=40 call returns 40 on a 64B file.
    /// FIXED: the doc records the true inputs (oi=8/oo=4,
    /// len 16, full copy).
    #[test]
    fn defect_n_w25cf_rev2_ofx_inputs_transposed() {
        // Premise: the persona feeds oi=8/oo=4 len=16.
        let init = read_anchor(INIT_C);
        assert!(
            init.contains("oi = 8;"),
            "F-2 premise gone: persona ofx inputs changed"
        );
        // FIXED: the doc records the true call inputs (the
        // real len is 16 and the call was oi=8/oo=4).
        let doc = read_anchor(LANE_DOC);
        assert!(
            !doc.contains("request 40 returns 16"),
            "F-W25CF-REV-2 unhealed: doc still records the invented off_in=24 len=40 clamp"
        );
    }

    /// F-W25CF-REV-3 (nn): the record's fix stage lays
    /// "pmix + pmpt + pipe pf[]" and par "copies from off 48
    /// len 32 into pmix" -- `pmix` appears in zero committed
    /// surfaces, the mount target is `pmnt`, the pipe is
    /// created in the pin stage (:540), and par is a
    /// NULL-offset door: `w25cf_lseek(fi, 48, SEEK_SET)` +
    /// `w25cf_cfr(fi, 0, fo, 0, 4096, 0)` into pdst -- the
    /// clamp is len 4096 -> 16. FIXED: the surfaces name
    /// pmnt, drop pmix, and record par's true inputs.
    #[test]
    fn defect_n_w25cf_rev3_par_fixture_phantoms() {
        // Premise: the persona carries pmnt, never pmix/pmpt,
        // and par is the NULL-offset len-4096 clamp.
        let init = read_anchor(INIT_C);
        assert_eq!(count(&init, "pmix"), 0, "F-3 premise gone: pmix exists");
        assert_eq!(count(&init, "pmpt"), 0, "F-3 premise gone: pmpt exists");
        assert!(
            init.contains("w25cf_cfr(fi, 0, fo, 0, 4096, 0)"),
            "F-3 premise gone: par call shape changed"
        );
        // FIXED: the doc no longer names the phantom fixture
        // and records the true par inputs.
        let doc = read_anchor(LANE_DOC);
        assert!(
            !doc.contains("pmix"),
            "F-W25CF-REV-3 unhealed: doc still names the phantom pmix fixture"
        );
        assert!(
            !doc.contains("len 32"),
            "F-W25CF-REV-3 unhealed: doc still records par's len as 32"
        );
        let sidecar = read_anchor(SIDECAR);
        assert!(
            !sidecar.contains("pmix"),
            "F-W25CF-REV-3 unhealed: sidecar still names the phantom pmix fixture"
        );
    }

    /// F-W25CF-REV-4 (nn): the record names `neg`'s operand
    /// "off_out beyond the inode ceiling" -- the committed
    /// persona feeds `oi = -8` (a negative off_in triggering
    /// the uint64 wrap check, honest in its own comment)
    /// with `oo = 8`; the wire `neg rc=-75` is correct, the
    /// prose operand + mechanism are not. FIXED: the
    /// surfaces name off_in and the wrap check.
    #[test]
    fn defect_n_w25cf_rev4_neg_operand_mislabeled() {
        // Premise: the persona feeds off_in=-8.
        let init = read_anchor(INIT_C);
        assert!(
            init.contains("oi = -8;"),
            "F-4 premise gone: persona neg input changed"
        );
        assert!(
            init.contains("a negative off_in"),
            "F-4 premise gone: persona neg comment changed"
        );
        // FIXED: the doc's refusal prose names off_in, not
        // "off_out beyond the inode ceiling".
        let doc = read_anchor(LANE_DOC);
        assert!(
            !doc.contains("off_out beyond the inode ceiling"),
            "F-W25CF-REV-4 unhealed: doc still names off_out/ceiling for neg"
        );
        let sidecar = read_anchor(SIDECAR);
        assert!(
            !sidecar.contains("off_out beyond"),
            "F-W25CF-REV-4 unhealed: sidecar still names off_out for neg"
        );
    }
}
