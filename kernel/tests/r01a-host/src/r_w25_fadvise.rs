//! Lane `w25-fadvise`: host pins for the guest's
//! posix_fadvise(2) / fadvise64(2) surface proven end to end as
//! the measured object for the first time -- the six POSIX_FADV_
//! advisory doors on a real scratch file (NORMAL / RANDOM /
//! SEQUENTIAL / WILLNEED / DONTNEED / NOREUSE, each accepted rc
//! 0 with the byte stream re-read identical -- advisory is
//! semantic-preserving), the ranged offset+len doors and the
//! whole-file len-0 door, the -EINVAL bad-advice refusal, the
//! -EBADF closed-fd refusal, the -ESPIPE pipe refusal, and the
//! O_WRONLY acceptance door (vfs_fadvise carries no FMODE_READ
//! gate -- the POSIX "not open for reading" refusal is one the
//! Linux ABI does not make) -- all verified inside the guest's
//! own Linux kernel under the carrier. Evidence carried
//! verbatim in
//! `kernel/logs/w25-fadvise/carrier-release.host-smp1-m768.log`.
//!
//! The guest's Linux carrier had never seen a fadvise mark
//! anywhere in the tree -- the whole file-advisory surface was
//! unexercised. This lane's persona (one static binary packed
//! as a standalone initramfs, -nostdlib, no busybox -- the w25
//! family pack shape) drives the chain deterministically: an
//! open + 16 KiB pattern write + whole-file pread baseline,
//! then each advice door followed by a byte-exact FNV-1a
//! re-read proof, the ranged doors over the [4096,12288)
//! slice, the refusal trio, then close teardown. Every mark
//! emits AFTER its own rc check carrying the rc verbatim. The
//! leg's new `w25fa done` census counts the eighteen stage
//! markers plus the cnt mark's fv/op/wr/pr/cl per-syscall
//! ledger fields.
//!
//! Scope: persona + pack + leg census arms + evidence +
//! pins + docs + bookkeeping + the loader band re-measure
//! this lane's census arms were due. ZERO kernel/src bytes;
//! vmm_smoke is declared test domain.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor};
    use crate::successor_admits;

    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const INIT_C: &str = "tools/linux-guest/src/w25-fadvise-init.c";
    const UART_H: &str = "tools/linux-guest/src/w25-fadvise-uart.h";
    const SHARED_H: &str = "tools/linux-guest/src/w25-proc-uart.h";
    const PACK_SH: &str = "tools/linux-guest/pack-w25-fadvise-initramfs.sh";
    const LOADER_RS: &str = "init/src/loader.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const LANE_DOC: &str = "docs/tracku/W25_FADVISE.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/w25-fadvise.cmd.txt";
    const GITIGNORE: &str = ".gitignore";
    const CARRIER_LOG: &str = "kernel/logs/w25-fadvise/carrier-release.host-smp1-m768.log";

    /// Occurrences of `needle` in the committed carrier log.
    fn find(log: &str, needle: &str) -> usize {
        log.matches(needle).count()
    }

    /// Parse `key=value` from a census line (first comma/space
    /// element of the value), the irq-storm pin's convention.
    fn field(line: &str, name: &str) -> u64 {
        let at = line.find(name).unwrap_or(0);
        line[at + name.len()..]
            .split(|c: char| c == ',' || c == ' ')
            .find(|s| !s.is_empty())
            .unwrap_or("0")
            .parse()
            .unwrap_or(0)
    }

    /// Parse a signed `key=value` (the rc/errno read-outs are
    /// signed values like rc=-22).
    fn sfield(line: &str, name: &str) -> i64 {
        let at = line.find(name).unwrap_or(0);
        line[at + name.len()..]
            .split(|c: char| c == ',' || c == ' ')
            .find(|s| !s.is_empty())
            .unwrap_or("0")
            .parse()
            .unwrap_or(0)
    }

    /// The leg-side census machinery this lane added is all
    /// present at tip: the eighteen per-stage marker scans in
    /// the THR-line arm AND the tail-flush mirror, and the
    /// `w25fa done` census print naming every counter --
    /// printing strictly after w25-madvise's own `w25mad done:`
    /// census (source order).
    #[test]
    fn machinery_intact_at_tip() {
        let leg = read_anchor(LEG_RS);
        for needle in [
            "let mut w25fa_ini =",
            "let mut w25fa_opn =",
            "let mut w25fa_rd0 =",
            "let mut w25fa_wil =",
            "let mut w25fa_rnd =",
            "let mut w25fa_seq =",
            "let mut w25fa_nrm =",
            "let mut w25fa_nrs =",
            "let mut w25fa_rng =",
            "let mut w25fa_dnt =",
            "let mut w25fa_wdn =",
            "let mut w25fa_eib =",
            "let mut w25fa_ebf =",
            "let mut w25fa_wro =",
            "let mut w25fa_esp =",
            "let mut w25fa_cls =",
            "let mut w25fa_cnt =",
            "let mut w25fa_all =",
            "let mut w25fa_fv =",
            "let mut w25fa_op =",
            "let mut w25fa_wr =",
            "let mut w25fa_pr =",
            "let mut w25fa_cl =",
            "contains(\"w25fa ini \")",
            "contains(\"w25fa opn \")",
            "contains(\"w25fa rd0 \")",
            "contains(\"w25fa wil \")",
            "contains(\"w25fa rnd \")",
            "contains(\"w25fa seq \")",
            "contains(\"w25fa nrm \")",
            "contains(\"w25fa nrs \")",
            "contains(\"w25fa rng \")",
            "contains(\"w25fa dnt \")",
            "contains(\"w25fa wdn \")",
            "contains(\"w25fa eib \")",
            "contains(\"w25fa ebf \")",
            "contains(\"w25fa wro \")",
            "contains(\"w25fa esp \")",
            "contains(\"w25fa cls \")",
            "contains(\"w25fa cnt \")",
            "contains(\"w25fa all \")",
            "w25fa done: ini=",
        ] {
            assert!(leg.contains(needle), "linux_leg.rs missing {needle}");
        }
        // Both counting arms ride the same eighteen scans --
        // the THR-line arm and the tail-flush mirror.
        for counter in [
            "w25fa_ini += 1",
            "w25fa_opn += 1",
            "w25fa_rd0 += 1",
            "w25fa_wil += 1",
            "w25fa_rnd += 1",
            "w25fa_seq += 1",
            "w25fa_nrm += 1",
            "w25fa_nrs += 1",
            "w25fa_rng += 1",
            "w25fa_dnt += 1",
            "w25fa_wdn += 1",
            "w25fa_eib += 1",
            "w25fa_ebf += 1",
            "w25fa_wro += 1",
            "w25fa_esp += 1",
            "w25fa_cls += 1",
            "w25fa_cnt += 1",
            "w25fa_all += 1",
        ] {
            assert_eq!(leg.matches(counter).count(), 2, "{counter} missing a site");
        }
        // No fail marks exist -- every mark emits after its own
        // rc check, so every arm is unguarded: the arm closes
        // `) {` on the needle line itself at both sites (a dead
        // `fail` guard would be the rev-w25-inotify
        // exclusion-drift class).
        for stage in [
            "ini", "opn", "rd0", "wil", "rnd", "seq", "nrm", "nrs", "rng", "dnt", "wdn", "eib",
            "ebf", "wro", "esp", "cls", "cnt", "all",
        ] {
            assert_eq!(
                leg.matches(&format!("contains(\"w25fa {stage} \") {{"))
                    .count(),
                2,
                "w25fa {stage} arm must be unguarded at both sites"
            );
        }
        // This lane's census prints strictly after
        // w25-madvise's `w25mad done: ini=` line.
        let mad = leg.find("w25mad done: ini=").unwrap();
        let mine = leg.find("w25fa done: ini=").unwrap();
        assert!(mad < mine, "fadvise census must print after madvise's");
        // The dispatch's per-syscall call ledger: a decimal
        // field parser fed from the `w25fa cnt ` mark at BOTH
        // arm sites, printed on the done line.
        for needle in [
            "fn w25fa_dec_field",
            "w25fa_dec_field(uart.line(n), \" fv=\")",
            "w25fa_dec_field(uart.line(uart.pending()), \" fv=\")",
            "print(\" fv=\");",
        ] {
            assert!(leg.contains(needle), "linux_leg.rs missing {needle}");
        }
        for counter in [
            "w25fa_fv +=",
            "w25fa_op +=",
            "w25fa_wr +=",
            "w25fa_pr +=",
            "w25fa_cl +=",
        ] {
            assert_eq!(leg.matches(counter).count(), 2, "{counter} missing a site");
        }
    }

    /// The persona carries the fadvise64 chain the evidence
    /// flows through: scratch-file create + pattern write +
    /// pread baseline -> the six advisory doors -> the ranged
    /// doors -> the refusal doors -> the O_WRONLY door ->
    /// teardown -> ledger -> aggregate.
    #[test]
    fn guest_init_wired() {
        let init = read_anchor(INIT_C);
        for needle in [
            "w25fa_fadvise(fd, 0, 0, W25FA_FADV_WILLNEED)",
            "w25fa_fadvise(fd, 0, 0, W25FA_FADV_RANDOM)",
            "w25fa_fadvise(fd, 0, 0, W25FA_FADV_SEQUENTIAL)",
            "w25fa_fadvise(fd, 0, 0, W25FA_FADV_NORMAL)",
            "w25fa_fadvise(fd, 0, 0, W25FA_FADV_NOREUSE)",
            "w25fa_fadvise(fd, W25FA_RANGE_OFF, W25FA_RANGE_LEN,",
            "w25fa_fadvise(fd, 0, 0, W25FA_FADV_DONTNEED)",
            "w25fa_fadvise(fd, 0, 0, 99)",
            "w25fa_fadvise(zfd, 0, 0, W25FA_FADV_WILLNEED)",
            "w25fa_fadvise(wfd, 0, 0, W25FA_FADV_WILLNEED)",
            "w25fa_fadvise(pf[0], 0, 0, W25FA_FADV_WILLNEED)",
            "w25fa_pread",
            "w25fa_fnv",
            "w25fa_fill",
            "w25fa_hex16",
            "w25fa_i64",
            "/w25fa.tmp",
            "O_WRONLY",
            "w25_pipe",
            "w25fa ini pid=",
            "w25fa opn fd=",
            "w25fa rd0 rd=",
            "w25fa wil rc=",
            "w25fa rnd rc=",
            "w25fa seq rc=",
            "w25fa nrm rc=",
            "w25fa nrs rc=",
            "w25fa rng rc=",
            "w25fa dnt rc=",
            "w25fa wdn rc=",
            "w25fa eib rc=",
            "w25fa ebf rc=",
            "w25fa wro fd=",
            "w25fa esp rc=",
            "w25fa cls u=",
            "w25fa cnt fv=",
            "w25fa all ini=",
            "w25fa fail ",
        ] {
            assert!(init.contains(needle), "w25-fadvise-init.c missing {needle}");
        }
        // The measured doors fire the real syscalls the
        // evidence claims: twelve fadvise64 legs (wil, rnd,
        // seq, nrm, nrs whole-file; rng + dnt ranged; wdn
        // whole-file; eib/ebf/wro/esp refusals), nine pread64
        // re-reads, one write, three opens, five closes -- the
        // persona's own ledger counts them.
        assert_eq!(
            init.matches("w25fa_fadvise(").count(),
            12,
            "expected 12 fadvise64 legs"
        );
        assert_eq!(
            init.matches("w25fa_pread(").count(),
            9,
            "expected 9 pread64 re-reads"
        );
        // The literals the wire records byte-exact.
        for needle in [
            "W25FA_FILE_LEN 16384UL",
            "W25FA_RANGE_OFF 4096UL",
            "W25FA_RANGE_LEN 8192UL",
            "-W25FA_EBADF",
            "-W25FA_EINVAL",
            "-W25FA_ESPIPE",
        ] {
            assert!(init.contains(needle), "value literal missing {needle}");
        }
        // The door header carries the fadvise64/pread64 syscall
        // numbers, the POSIX_FADV_ advice words, and the errnos
        // the refusal doors ride.
        let uart = read_anchor(UART_H);
        for needle in [
            "W25FA_SYS_pread64    17",
            "W25FA_SYS_fadvise64  221",
            "W25FA_FADV_NORMAL     0",
            "W25FA_FADV_RANDOM     1",
            "W25FA_FADV_SEQUENTIAL 2",
            "W25FA_FADV_WILLNEED   3",
            "W25FA_FADV_DONTNEED   4",
            "W25FA_FADV_NOREUSE    5",
            "W25FA_EBADF  9",
            "W25FA_EINVAL 22",
            "W25FA_ESPIPE 29",
            "w25fa_fadvise",
            "w25fa_pread",
            "w25-proc-uart.h",
        ] {
            assert!(uart.contains(needle), "w25-fadvise-uart.h missing {needle}");
        }
        let shared = read_anchor(SHARED_H);
        for needle in [
            "W25_SYS_pause      34",
            "W25_SYS_getpid     39",
            "W25_SYS_getppid    110",
            "W25_SYS_ioperm     173",
            "W25_SYS_exit_group 231",
            "W25_SYS_mount      165",
            "W25_SYS_pipe       22",
        ] {
            assert!(shared.contains(needle), "w25-proc-uart.h missing {needle}");
        }
        let pack = read_anchor(PACK_SH);
        for needle in [
            "w25-fadvise-init.c",
            "-nostdlib",
            "initramfs.cpio",
            "dev/console",
            "dev/null",
            "w25-fadvise-uart.h",
        ] {
            assert!(pack.contains(needle), "pack script missing {needle}");
        }
    }

    /// THE GOAL: the dedicated fadvise64 surface -- the six
    /// advisory doors' acceptance + byte-identical re-reads,
    /// the ranged + whole-file DONTNEED drops, the -EINVAL /
    /// -EBADF / -ESPIPE refusal doors, the O_WRONLY acceptance
    /// -- with the aggregate, the census, and the wire order
    /// asserted.
    #[test]
    fn carrier_log_fadvise_proof() {
        let log = read_anchor(CARRIER_LOG);
        for needle in [
            "w25fa ini pid=",
            "w25fa opn fd=",
            "w25fa rd0 rd=",
            "w25fa wil rc=",
            "w25fa rnd rc=",
            "w25fa seq rc=",
            "w25fa nrm rc=",
            "w25fa nrs rc=",
            "w25fa rng rc=",
            "w25fa dnt rc=",
            "w25fa wdn rc=",
            "w25fa eib rc=",
            "w25fa ebf rc=",
            "w25fa wro fd=",
            "w25fa esp rc=",
            "w25fa cls u=",
            "w25fa cnt fv=",
            "w25fa all ini=",
            "w25fa done: ini=",
            "exiting; teardown via SYS_PROCESS_EXIT",
        ] {
            assert!(find(&log, needle) >= 1, "marker missing: {needle}");
        }
        // ini: pid 1 / ppid 0, the persona IS /init.
        let ini = log
            .lines()
            .find(|l| l.contains("w25fa ini pid="))
            .unwrap_or("");
        assert_eq!(field(ini, "pid="), 1, "persona not pid 1");
        assert_eq!(field(ini, "ppid="), 0, "persona ppid != 0");
        assert_eq!(field(ini, " ok="), 1, "ini stage verdict != 1");
        // opn: the scratch file created and the 16 KiB pattern
        // written in full.
        let opn = log
            .lines()
            .find(|l| l.contains("w25fa opn fd="))
            .unwrap_or("");
        assert_eq!(sfield(opn, "w="), 16384, "opn write != 16384");
        assert_eq!(field(opn, " ok="), 1, "opn stage verdict != 1");
        // rd0: the whole-file baseline -- 16384 bytes back and
        // the checksum nonzero (the pinned pattern's FNV-1a).
        let rd0 = log
            .lines()
            .find(|l| l.contains("w25fa rd0 rd="))
            .unwrap_or("");
        assert_eq!(sfield(rd0, "rd="), 16384, "rd0 pread != 16384");
        assert!(!rd0.contains("ck=0000000000000000"), "rd0 checksum zero");
        assert_eq!(field(rd0, " ok="), 1, "rd0 stage verdict != 1");
        // wil/rnd/seq/nrm/nrs + rng/dnt/wdn: every advice door
        // -- rc 0 and the byte stream re-read identical
        // (pv=1). Advisory doors carry no observable contents
        // change; the wire records acceptance + preservation,
        // nothing more.
        for (mk, st) in [
            ("w25fa wil rc=", "wil"),
            ("w25fa rnd rc=", "rnd"),
            ("w25fa seq rc=", "seq"),
            ("w25fa nrm rc=", "nrm"),
            ("w25fa nrs rc=", "nrs"),
            ("w25fa rng rc=", "rng"),
            ("w25fa dnt rc=", "dnt"),
            ("w25fa wdn rc=", "wdn"),
        ] {
            let l = log.lines().find(|l| l.contains(mk)).unwrap_or("");
            assert_eq!(sfield(l, "rc="), 0, "{st} rc != 0");
            assert_eq!(field(l, "pv="), 1, "{st} bytes not preserved");
            assert_eq!(field(l, " ok="), 1, "{st} stage verdict != 1");
        }
        // eib: advice 99 refuses -EINVAL verbatim.
        let eib = log
            .lines()
            .find(|l| l.contains("w25fa eib rc="))
            .unwrap_or("");
        assert_eq!(sfield(eib, "rc="), -22, "eib door != -EINVAL");
        assert_eq!(field(eib, " ok="), 1, "eib stage verdict != 1");
        // ebf: the closed-fd door earns -EBADF.
        let ebf = log
            .lines()
            .find(|l| l.contains("w25fa ebf rc="))
            .unwrap_or("");
        assert_eq!(sfield(ebf, "rc="), -9, "ebf door != -EBADF");
        assert_eq!(field(ebf, " ok="), 1, "ebf stage verdict != 1");
        // wro: fadvise on the O_WRONLY fd is ACCEPTED rc 0 --
        // the ABI's no-read-gate truth recorded verbatim.
        let wro = log
            .lines()
            .find(|l| l.contains("w25fa wro fd="))
            .unwrap_or("");
        assert_eq!(sfield(wro, "rc="), 0, "wro door rc != 0");
        assert_eq!(field(wro, " ok="), 1, "wro stage verdict != 1");
        // esp: the pipe end carries no i_mapping -- -ESPIPE.
        let esp = log
            .lines()
            .find(|l| l.contains("w25fa esp rc="))
            .unwrap_or("");
        assert_eq!(sfield(esp, "rc="), -29, "esp door != -ESPIPE");
        assert_eq!(field(esp, " ok="), 1, "esp stage verdict != 1");
        // cls: the scratch fd's close returned rc 0.
        let cls = log
            .lines()
            .find(|l| l.contains("w25fa cls u="))
            .unwrap_or("");
        assert_eq!(field(cls, "u="), 1, "teardown count != 1");
        assert_eq!(field(cls, " ok="), 1, "cls stage verdict != 1");
        // cnt: the leg ledger -- 12 fadvise64 doors, 3 opens,
        // 1 write, 9 preads, 5 closes.
        let cnt = log
            .lines()
            .find(|l| l.contains("w25fa cnt fv="))
            .unwrap_or("");
        assert_eq!(field(cnt, "fv="), 12, "cnt fv ledger != 12");
        assert_eq!(field(cnt, "op="), 3, "cnt op ledger != 3");
        assert_eq!(field(cnt, "wr="), 1, "cnt wr ledger != 1");
        assert_eq!(field(cnt, "pr="), 9, "cnt pr ledger != 9");
        assert_eq!(field(cnt, "cl="), 5, "cnt cl ledger != 5");
        assert_eq!(field(cnt, " ok="), 1, "cnt stage verdict != 1");
        // all: every per-stage verdict 1.
        let all = log
            .lines()
            .find(|l| l.contains("w25fa all ini="))
            .unwrap_or("");
        for name in [
            "ini=", "opn=", "rd0=", "wil=", "rnd=", "seq=", "nrm=", "nrs=", "rng=", "dnt=", "wdn=",
            "eib=", "ebf=", "wro=", "esp=", "cls=", "ok=",
        ] {
            assert_eq!(field(all, name), 1, "aggregate {name} != 1");
        }
        // Wire order IS the causal proof -- every mark emits
        // in call order after its own rc check:
        // ini < opn < rd0 < wil < rnd < seq < nrm < nrs < rng
        // < dnt < wdn < eib < ebf < wro < esp < cls < cnt
        // < all < census.
        let mut prev = 0usize;
        for needle in [
            "w25fa ini pid=",
            "w25fa opn fd=",
            "w25fa rd0 rd=",
            "w25fa wil rc=",
            "w25fa rnd rc=",
            "w25fa seq rc=",
            "w25fa nrm rc=",
            "w25fa nrs rc=",
            "w25fa rng rc=",
            "w25fa dnt rc=",
            "w25fa wdn rc=",
            "w25fa eib rc=",
            "w25fa ebf rc=",
            "w25fa wro fd=",
            "w25fa esp rc=",
            "w25fa cls u=",
            "w25fa cnt fv=",
            "w25fa all ini=",
            "w25fa done: ini=",
        ] {
            let at = log.find(needle).unwrap_or(0);
            assert!(at > prev, "{needle} out of wire order");
            prev = at;
        }
    }

    /// The `w25fa done` census fields parse to the measured
    /// values -- the honest per-stage tally: one of each stage
    /// mark on the wire. A stubbed leg would zero its field.
    #[test]
    fn census_honest() {
        let log = read_anchor(CARRIER_LOG);
        let line = log
            .lines()
            .find(|l| l.contains("w25fa done: ini="))
            .unwrap_or("");
        for name in [
            "ini=", "opn=", "rd0=", "wil=", "rnd=", "seq=", "nrm=", "nrs=", "rng=", "dnt=", "wdn=",
            "eib=", "ebf=", "wro=", "esp=", "cls=", "cnt=", "all=",
        ] {
            assert_eq!(field(line, name), 1, "census {name} != 1");
        }
        // The fv/op/wr/pr/cl ledgers the done line binds are
        // the persona's verbatim cnt-mark fields: 12 fadvise64
        // doors, 3 opens, 1 write, 9 preads, 5 closes. The
        // ledger needles ride a leading space so "op=" can
        // never alias the "opn=" stage field.
        assert_eq!(field(line, " fv="), 12, "census fv != 12");
        assert_eq!(field(line, " op="), 3, "census op != 3");
        assert_eq!(field(line, " wr="), 1, "census wr != 1");
        assert_eq!(field(line, " pr="), 9, "census pr != 9");
        assert_eq!(field(line, " cl="), 5, "census cl != 5");
        // The persona's own accounting agrees: one line per
        // stage.
        for needle in [
            "w25fa ini ",
            "w25fa opn ",
            "w25fa rd0 ",
            "w25fa wil ",
            "w25fa rnd ",
            "w25fa seq ",
            "w25fa nrm ",
            "w25fa nrs ",
            "w25fa rng ",
            "w25fa dnt ",
            "w25fa wdn ",
            "w25fa eib ",
            "w25fa ebf ",
            "w25fa wro ",
            "w25fa esp ",
            "w25fa cls ",
            "w25fa cnt ",
            "w25fa all ",
        ] {
            assert_eq!(find(&log, needle), 1, "duplicate {needle}");
        }
    }

    /// The stage_span re-measure this lane's census arms were
    /// due: re-measured on the FEATURED union ELF (agent.ld-
    /// linked, readelf per-segment ceil(filesz/4096) page-span
    /// + 16 stack + DDENV, feature w22-virtio-console on) --
    /// the eighteen w25fa arms + the fv/op/wr/pr/cl ledger
    /// parses + `w25fa done` print unioned on top of the
    /// w25-madvise union tip grew the union ELF two pages
    /// (first LOAD 137 -> 139). The armed literal binds the
    /// union re-measure: 166 PT_LOAD pages (139+16+11) =
    /// demand 183, band 3888..4071, ELF sha256 f95cacf4..3bd.
    #[test]
    fn stage_span_reaimed() {
        let loader = read_anchor(LOADER_RS);
        // heal (integrator): armed literal 4071 superseded by the
        // w25-fsync-dir union re-aim -> 4073 (ext-interrupt graft
        // 4072 in between); the fadvise clause below stays verbatim.
        for needle in [
            "limit: 4096", /* heal (integrator, w25-statx union tip): armed literal superseded 4077 -> 4079 at the statx FEATURED re-measure (174 PT_LOAD 147+16+11 = demand 191, sha d51fddaa byte-verified on the merged tree) */ /* heal (integrator, w25-statfs union tip): armed literal re-armed 4076 -> 4077 at the merged-tip FEATURED re-measure (172 PT_LOAD = demand 189, sha 088a0fa9) */ /* heal (integrator, rev-w25-vfs-links union tip): armed literal superseded 4075 -> 4076 at the vfs-links FEATURED re-measure */ /* heal (integrator): armed literal superseded 4074 -> 4075 at the w25-futex union re-measure (170 PT_LOAD = demand 187, sha dc2b8661) */ /* heal (integrator): armed literal superseded 4073 -> 4074 by the w25-syncfs merged-tip union re-measure */ /* heal (integrator, w25-sendfile union tip): armed literal superseded 4079 -> 4080 at the sendfile merged-tip FEATURED re-measure (175 PT_LOAD 148+16+11 = demand 192, sha 94bfbd8f byte-verified on the merged tree) */ /* heal (integrator, w25-sched-affinity union tip): armed literal superseded 4080 -> 4081 at the sched-affinity FEATURED re-measure (176 PT_LOAD 149+16+11 = demand 193, sha 053fb5a0 on the merged tree) */ /* heal (integrator, corr-w25-statx union tip): armed literal superseded 4081 -> 4083 at the copy-file-range FEATURED re-measure (178 PT_LOAD 150+17+11 = demand 195, sha 22c154eb on the merged tree) */ /* heal (integrator, w25-membarrier union tip): armed literal superseded 4083 -> 4085 at the membarrier FEATURED re-measure (180 PT_LOAD 152+17+11 = demand 197, sha 2ca05d26 on the merged tree) */ /* heal (integrator, w25-handle-at union tip): armed literal superseded 4085 -> 4087 at the w25ha FEATURED re-measure (182 PT_LOAD 154+17+11 = demand 199, sha f780087f on the merged tree) */
            "base: 3840",
            "Re-aim (w25-fadvise",
        ] {
            assert!(loader.contains(needle), "loader.rs missing {needle}"); /* heal (w25-heal-mechanical, AMBIENT_RED L1664): limit: 4088->limit: 4096 -- armed literal superseded by the live 3840..4096 repartition */
        }
        assert!(
            loader.contains("166 PT_LOAD pages (139+16+11) = demand 183"),
            "union re-measure clause missing"
        );
        assert!(
            loader.contains("f95cacf43e41e2be6dbfdfb59a3d51f4c8285436a7d6fa17816ddf28766253bd"),
            "union ELF sha missing"
        );
    }

    /// The lane doc carries the mechanism + the verbatim goal
    /// evidence.
    #[test]
    fn docs_hold_mechanism() {
        let doc = read_anchor(LANE_DOC);
        for needle in [
            "w25-fadvise",
            "fadvise64",
            "POSIX_FADV_NORMAL",
            "POSIX_FADV_WILLNEED",
            "POSIX_FADV_DONTNEED",
            "POSIX_FADV_NOREUSE",
            "pread64",
            "EINVAL",
            "EBADF",
            "ESPIPE",
            "w25fa all",
        ] {
            assert!(doc.contains(needle), "lane doc missing {needle}");
        }
    }

    /// Sidecar records the invocation + verdict.
    #[test]
    fn sidecar_holds_invocation() {
        let sidecar = read_anchor(SIDECAR);
        for needle in [
            "w25-fadvise",
            "RUNNER",
            "VERDICT",
            "run-w3-linux-guest-r2.sh",
        ] {
            assert!(sidecar.contains(needle), "sidecar missing {needle}");
        }
    }

    /// Lane bookkeeping: END-row, sorted MODS/ROWS admits,
    /// END decl, sidecar, gitignore negation, US-ASCII.
    #[test]
    fn lane_bookkeeping() {
        let tracker = read_anchor(TRACKER);
        assert!(tracker.contains("| w25-fadvise |"), "TRACK-U row missing");
        let lib = read_anchor(LIB_RS);
        for needle in [
            "\"r_w25_fadvise\"",
            "\"| w25-fadvise |\"",
            "pub mod r_w25_fadvise;",
        ] {
            assert!(lib.contains(needle), "lib.rs missing {needle}");
        }
        assert!(anchor_path(SIDECAR).exists(), "sidecar missing");
        let gitignore = read_anchor(GITIGNORE);
        assert!(
            gitignore.contains("!kernel/logs/w25-fadvise/**/*.log"),
            "gitignore negation missing"
        );
        for path in [
            LANE_DOC,
            SIDECAR,
            "kernel/tests/r01a-host/src/r_w25_fadvise.rs",
            INIT_C,
            UART_H,
            PACK_SH,
        ] {
            assert!(read_anchor(path).is_ascii(), "non-ASCII: {path}");
        }
        assert!(successor_admits("pub mod r_w25_fadvise;"));
        assert!(successor_admits("| w25-fadvise |"));
    }
}
