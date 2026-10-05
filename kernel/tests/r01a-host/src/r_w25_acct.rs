//! Lane `w25-acct`: host pins for the guest's BSD process
//! accounting surface proven end to end for the first time as
//! a dedicated persona path. Evidence carried verbatim in
//! `kernel/logs/w25-acct/carrier-release.host-smp1-m768.log`.
//!
//! Prior legs proved process wiring (w25-fork-exec,
//! w25-process-lifecycle, w25-pthread), IPC transports
//! (w25-fifo-pipe, w25-unix-socket, w25-posix-mq, the SysV
//! trio), signal delivery (w25-signal-delivery), debug control
//! (w25-ptrace), and the kernel-log boundary
//! (w25-syslog-kmsg) -- but the accounting door itself
//! (sys_acct: the acct(2) arm that makes every do_exit append
//! an acct_v3 record) was never exercised. This lane's persona
//! (one static -nostdlib binary packed as a standalone
//! initramfs) creates `/acct.log` on the tmpfs rootfs --
//! CONFIG_BSD_PROCESS_ACCT is pinned in the guest build (the
//! decompressed vmlinux's kallsyms carry __x64_sys_acct,
//! acct_on, acct_process, acct_collect, acct_v3 -- the live
//! path, not the -ENOSYS bound), so `acct("/acct.log")` arms
//! it -> a forked child prctl(PR_SET_NAME)s itself
//! "w25ackid", marks its arm while the parent sits inside
//! wait4 (single-writer COM1), burns ~3s of pure user CPU so
//! ac_utime decodes nonzero, and exits 7 -> the kernel
//! appends the record inside do_exit before the reap -> the
//! parent reaps `st=0x0700 xst=7`, opens the file O_RDONLY,
//! reads the bytes back IN THE SAME BOOT (`n=64 nrec=1`), and
//! parses the acct_v3 fields verbatim: ac_comm=w25ackid,
//! ac_exitcode=0x700, ac_pid the forked child, ac_ppid=1,
//! ac_uid=0, AFORK set, comp_t-decoded utime/stime, the raw
//! ac_etime bits -> `acct(NULL)` disarms -> the errno bounds
//! follow with accounting off: missing path -ENOENT,
//! /dev/null not-a-regular-file -EACCES, and a setuid(65534)
//! child's -EPERM (CAP_SYS_PACCT checked before the open --
//! the dropped child cannot write COM1, so its verbatim rc
//! rides a pipe to the parent's print and its exit-5 reap
//! writes no record).
//!
//! Census discipline (dispatch contract): every counted
//! `w25ac <stage>`/`w25ax <stage>` mark is emitted ONLY after
//! its stage's rc check passes -- an aborting stage emits
//! `w25ac fail <stage>`/`w25ax fail <stage>` instead, a line
//! the stage needles structurally cannot alias (the `fail`
//! token sits between the prefix and the stage name), so the
//! census needs zero fail-exclusion guards (the
//! F-W25EFD-REV-1 emit-before-check defect class cannot exist
//! here). Honest bound: a -ENOSYS/-EINVAL answer on arm marks
//! the stage `fail` verbatim and parks. The leg's `w25ac
//! done` census counts the twelve stage markers.
//!
//! Scope: persona + pack + leg census arms + evidence + pins +
//! docs + bookkeeping. ZERO kernel/src bytes; vmm_smoke is
//! declared test domain.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor};
    use crate::successor_admits;

    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const INIT_C: &str = "tools/linux-guest/src/w25-acct-init.c";
    const UART_H: &str = "tools/linux-guest/src/w25-acct-uart.h";
    const SHARED_H: &str = "tools/linux-guest/src/w25-proc-uart.h";
    const PACK_SH: &str = "tools/linux-guest/pack-w25-acct-initramfs.sh";
    const LOADER_RS: &str = "init/src/loader.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const LANE_DOC: &str = "docs/tracku/W25_ACCT.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/w25-acct.cmd.txt";
    const GITIGNORE: &str = ".gitignore";
    const CARRIER_LOG: &str = "kernel/logs/w25-acct/carrier-release.host-smp1-m768.log";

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

    /// Parse a signed `key=value` (the eno/reg/epm legs' rc
    /// fields carry the verbatim negatives).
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
    /// present at tip: the twelve per-stage marker scans in
    /// the THR-line arm AND the tail-flush mirror, and the
    /// `w25ac done` census print naming every counter. No
    /// fail-mark exclusions anywhere: the persona's abort
    /// lines carry `fail` between the prefix and the stage
    /// name (`w25ac fail arm`), which no `w25ac arm ` needle
    /// can match -- guards would be dead code by construction.
    #[test]
    fn machinery_intact_at_tip() {
        let leg = read_anchor(LEG_RS);
        for needle in [
            "let mut w25ac_ini",
            "let mut w25ac_fil",
            "let mut w25ac_arm",
            "let mut w25ac_xit",
            "let mut w25ac_rec",
            "let mut w25ac_ver",
            "let mut w25ac_dis",
            "let mut w25ac_eno",
            "let mut w25ac_reg",
            "let mut w25ac_epm",
            "let mut w25ac_all",
            "let mut w25ax_kid",
            "contains(\"w25ac init \")",
            "contains(\"w25ac fil \")",
            "contains(\"w25ac arm \")",
            "contains(\"w25ac xit \")",
            "contains(\"w25ac rec \")",
            "contains(\"w25ac ver \")",
            "contains(\"w25ac dis \")",
            "contains(\"w25ac eno \")",
            "contains(\"w25ac reg \")",
            "contains(\"w25ac epm \")",
            "contains(\"w25ac all \")",
            "contains(\"w25ax kid \")",
            "w25ac done: ini=",
        ] {
            assert!(leg.contains(needle), "linux_leg.rs missing {needle}");
        }
        // Both counting arms ride the same twelve scans --
        // the THR-line arm and the tail-flush mirror.
        for counter in [
            "w25ac_ini += 1",
            "w25ac_fil += 1",
            "w25ac_arm += 1",
            "w25ac_xit += 1",
            "w25ac_rec += 1",
            "w25ac_ver += 1",
            "w25ac_dis += 1",
            "w25ac_eno += 1",
            "w25ac_reg += 1",
            "w25ac_epm += 1",
            "w25ac_all += 1",
            "w25ax_kid += 1",
        ] {
            assert_eq!(leg.matches(counter).count(), 2, "{counter} missing a site");
        }
        // Structural guarantee: the persona's fail marks put
        // `fail` between prefix and stage, so no exclusion
        // clause can ever be needed on either arm -- assert
        // zero dead guards exist.
        assert_eq!(
            leg.matches("contains(\"w25ac fail").count(),
            0,
            "a w25ac fail guard would be dead code"
        );
        assert_eq!(
            leg.matches("contains(\"w25ax fail").count(),
            0,
            "a w25ax fail guard would be dead code"
        );
    }

    /// The persona carries the acct chain the evidence flows
    /// through: the /acct.log create + acct(path) arm + the
    /// PR_SET_NAME'd child + its COM1 mark under wait4 + the
    /// user-CPU spin + exit 7 + the parent's reap decode +
    /// the O_RDONLY same-boot read-back + the acct_v3 field
    /// parse (comm/pid/exitcode/ppid/uid/AFORK/utime/stime/
    /// io/rw/etime) + acct(NULL) disarm + the errno bounds
    /// (-ENOENT missing path, -EACCES non-regular, -EPERM
    /// dropped-privilege over the report pipe).
    #[test]
    fn guest_init_wired() {
        let init = read_anchor(INIT_C);
        for needle in [
            "w25-acct-uart.h",
            "w25_acct(\"/acct.log\")",
            "w25_acct(0)",
            "w25_acct(\"/no-such-dir/x\")",
            "w25_acct(\"/dev/null\")",
            "w25_prctl(W25_PR_SET_NAME, (unsigned long)name, 0, 0, 0)",
            "w25_setuid(65534)",
            "w25_wait4(c, &st, 0)",
            "w25_wait4(c2, &st, 0)",
            "(st & 0x7f) == 0",
            "(st >> 8) & 0xff",
            "w25_exit_group(7)",
            "rc == -W25_EPERM ? 5 : 4",
            "w25_pipe(pip)",
            "ac_comm_is_kid",
            "w25_av3_u32(r, 16) == (unsigned long)c",
            "w25_av3_u32(r, 4) == 0x700",
            "rc == -W25_ENOENT",
            "rc == -W25_EACCES",
            "rc == -W25_EPERM",
            "veridian-ldd guest: w25ac init pid=",
            "veridian-ldd guest: w25ac fil fd=",
            "veridian-ldd guest: w25ac fail fil",
            "veridian-ldd guest: w25ac arm",
            "veridian-ldd guest: w25ac fail arm",
            "veridian-ldd guest: w25ax kid pid=",
            "veridian-ldd guest: w25ax fail kid",
            "veridian-ldd guest: w25ac xit",
            "veridian-ldd guest: w25ac fail xit",
            "veridian-ldd guest: w25ac rec fd=",
            "veridian-ldd guest: w25ac fail rec",
            "veridian-ldd guest: w25ac ver ri=",
            "veridian-ldd guest: w25ac fail ver",
            "veridian-ldd guest: w25ac dis",
            "veridian-ldd guest: w25ac fail dis",
            "veridian-ldd guest: w25ac eno",
            "veridian-ldd guest: w25ac fail eno",
            "veridian-ldd guest: w25ac reg",
            "veridian-ldd guest: w25ac fail reg",
            "veridian-ldd guest: w25ac epm",
            "veridian-ldd guest: w25ac fail epm",
            "veridian-ldd guest: w25ac all fil=",
            "__attribute__((naked)) void _start(void)",
        ] {
            assert!(init.contains(needle), "persona missing {needle}");
        }
        // The counted marks emit only after the stage verdicts
        // are known: every `w25ac/w25ax fail <stage>` string in
        // the persona carries the `fail` token between the
        // prefix and the stage name -- the census needles can
        // structurally never match them.
        let fail_marks = init.matches(" guest: w25ac fail ").count()
            + init.matches(" guest: w25ax fail ").count();
        assert!(fail_marks >= 9, "fail-mark set thinned: {fail_marks}");
        // The wire-order contract: the accounting window is
        // arm < kid < xit < rec < ver < dis, and the errno
        // bounds probe AFTER disarm so they never perturb the
        // record stream.
        let fil = init.find("w25_open(\"/acct.log\", O_WRONLY").unwrap();
        let arm = init
            .find("rc = w25_acct(\"/acct.log\");\n    arm_ok")
            .unwrap();
        let kid = init.find("c = w25_fork()").unwrap();
        let xit = init.find("w = w25_wait4(c, &st, 0)").unwrap();
        let rec = init.find("w25_open(\"/acct.log\", O_RDONLY").unwrap();
        let dis = init.find("rc = w25_acct(0)").unwrap();
        let eno = init.find("rc = w25_acct(\"/no-such-dir/x\")").unwrap();
        let reg = init.find("rc = w25_acct(\"/dev/null\")").unwrap();
        assert!(
            fil < arm && arm < kid && kid < xit && xit < rec && rec < dis && dis < eno && eno < reg,
            "persona stage order wrong"
        );
        let uart = read_anchor(UART_H);
        for needle in [
            "w25-proc-uart.h",
            "W25_SYS_setuid 105",
            "W25_SYS_prctl  157",
            "W25_SYS_acct   163",
            "W25_PR_SET_NAME 15",
            "W25_EPERM   1",
            "W25_ENOENT  2",
            "W25_EACCES 13",
            "W25_ENOSYS 38",
            "W25_ACCT_V3_LEN 64",
            "W25_ACCT_COMM   16",
            "w25_av3_comp",
            "w25_sc1(W25_SYS_acct",
        ] {
            assert!(uart.contains(needle), "uart header missing {needle}");
        }
        // The shared door is byte-frozen by sibling rev pins --
        // it keeps carrying the raw-syscall layer this lane
        // rides (open/read/write/pipe/fork/wait4/pause)
        // unchanged.
        let shared = read_anchor(SHARED_H);
        for needle in [
            "W25_SYS_read       0",
            "W25_SYS_open       2",
            "W25_SYS_close      3",
            "W25_SYS_pipe       22",
            "W25_SYS_getpid     39",
            "W25_SYS_fork       57",
            "W25_SYS_wait4      61",
            "W25_SYS_getppid    110",
            "W25_SYS_mount      165",
            "W25_SYS_exit_group 231",
            "w25_com1_raw",
            "w25_ln_flush",
        ] {
            assert!(shared.contains(needle), "shared header missing {needle}");
        }
        let pack = read_anchor(PACK_SH);
        for needle in [
            "w25-acct-initramfs",
            "w25-acct-init.c",
            "-nostdlib",
            "070701",
            "dev/console",
            "dev/ttyS0",
            "TRAILER!!!",
            "[w25ac-acct] packed",
            "target/linux-guest",
        ] {
            assert!(pack.contains(needle), "pack script missing {needle}");
        }
    }

    /// The committed carrier log carries the whole acct chain
    /// verbatim and in causal order -- the wire order IS the
    /// proof: init < fil < arm < kid(ax) < xit < rec < ver <
    /// dis < eno < reg < epm < all < census.
    #[test]
    fn carrier_log_acct_proof() {
        let log = read_anchor(CARRIER_LOG);
        for needle in [
            "w25ac init pid=1 ppid=0",
            "w25ac fil fd=",
            "path=/acct.log ok=1",
            "w25ac arm rc=0 ok=1",
            "w25ax kid pid=",
            "comm=w25ackid ok=1",
            "w25ac xit st=00000700 xst=7 ok=1",
            "w25ac rec fd=",
            "nrec=1 ok=1",
            "w25ac ver ri=0",
            "ec=00000700",
            "comm=w25ackid ok=1",
            "w25ac dis rc=0 ok=1",
            "w25ac eno rc=-2 ok=1",
            "w25ac reg rc=-13 ok=1",
            "w25ac epm rc=-1 st=00000500 xst=5 ok=1",
            "w25ac all fil=1 arm=1 xit=1 rec=1 ver=1 dis=1 eno=1 reg=1 epm=1 ok=1",
            "w25ac done: ini=",
            "exiting; teardown via SYS_PROCESS_EXIT",
        ] {
            assert!(find(&log, needle) >= 1, "marker missing: {needle}");
        }
        // The arm came back 0: BSD accounting was live on the
        // guest (CONFIG_BSD_PROCESS_ACCT pinned -- the kallsyms
        // check, not a -ENOSYS bound).
        let arm = log
            .lines()
            .find(|l| l.contains("w25ac arm rc="))
            .unwrap_or("");
        assert_eq!(sfield(arm, "rc="), 0, "acct(path) rc != 0");
        // The child's comm landed in the record: the ver line's
        // pid matches the w25ax kid line's own pid print.
        let kid = log
            .lines()
            .find(|l| l.contains("w25ax kid pid="))
            .unwrap_or("");
        let ver = log
            .lines()
            .find(|l| l.contains("w25ac ver ri="))
            .unwrap_or("");
        let kid_pid = field(kid, "pid=");
        assert!(kid_pid > 1, "kid pid not real: {kid_pid}");
        assert_eq!(field(ver, "pid="), kid_pid, "record pid != kid pid");
        assert_eq!(field(ver, "ppid="), 1, "record ppid != 1");
        assert_eq!(field(ver, "uid="), 0, "record uid != 0");
        assert!(ver.contains("ec=00000700"), "record exitcode != 0x700");
        assert!(ver.contains("comm=w25ackid"), "record comm wrong");
        // utime decoded nonzero -- the child's user-CPU spin is
        // kernel-measured, not a field the struct happened to
        // carry (the "utime/stime present" proof).
        assert!(field(ver, "ut=") > 0, "record utime zero");
        assert!(ver.contains("etx="), "ac_etime field missing");
        // The reap decoded exit 7 from the accounted child.
        let xit = log
            .lines()
            .find(|l| l.contains("w25ac xit st="))
            .unwrap_or("");
        assert!(xit.contains("st=00000700"), "kid status != 0x700");
        assert_eq!(field(xit, "xst="), 7, "kid exit status != 7");
        // Same-boot read-back: n bytes = a whole number of
        // 64-byte acct_v3 records, at least one.
        let rec = log
            .lines()
            .find(|l| l.contains("w25ac rec fd="))
            .unwrap_or("");
        assert_eq!(field(rec, "n=") % 64, 0, "read-back not 64-aligned");
        assert!(field(rec, "nrec=") >= 1, "no records read back");
        // The honest errno bounds: -ENOENT missing path,
        // -EACCES non-regular, -EPERM dropped-privilege (its
        // exit-5 reap wrote no record -- accounting was off).
        let eno = log
            .lines()
            .find(|l| l.contains("w25ac eno rc="))
            .unwrap_or("");
        assert_eq!(sfield(eno, "rc="), -2, "missing-path acct != -ENOENT");
        let reg = log
            .lines()
            .find(|l| l.contains("w25ac reg rc="))
            .unwrap_or("");
        assert_eq!(sfield(reg, "rc="), -13, "non-regular acct != -EACCES");
        let epm = log
            .lines()
            .find(|l| l.contains("w25ac epm rc="))
            .unwrap_or("");
        assert_eq!(sfield(epm, "rc="), -1, "dropped acct != -EPERM");
        assert_eq!(field(epm, "xst="), 5, "epm child exit != 5");
        // The aggregate: every parent verdict held.
        let all = log
            .lines()
            .find(|l| l.contains("w25ac all fil="))
            .unwrap_or("");
        assert_eq!(field(all, "ok="), 1, "all verdict not ok");
        // No abort mark ever printed.
        for abort in [
            "w25ac fail fil",
            "w25ac fail arm",
            "w25ac fail xit",
            "w25ac fail rec",
            "w25ac fail ver",
            "w25ac fail dis",
            "w25ac fail eno",
            "w25ac fail reg",
            "w25ac fail epm",
            "w25ax fail kid",
        ] {
            assert_eq!(find(&log, abort), 0, "abort mark seen: {abort}");
        }
        // Wire order IS the causal proof.
        let ini = log.find("w25ac init pid=").unwrap();
        let fil = log.find("w25ac fil fd=").unwrap();
        let arm2 = log.find("w25ac arm rc=").unwrap();
        let kid2 = log.find("w25ax kid pid=").unwrap();
        let xit2 = log.find("w25ac xit st=").unwrap();
        let rec2 = log.find("w25ac rec fd=").unwrap();
        let ver2 = log.find("w25ac ver ri=").unwrap();
        let dis = log.find("w25ac dis rc=").unwrap();
        let eno2 = log.find("w25ac eno rc=").unwrap();
        let reg2 = log.find("w25ac reg rc=").unwrap();
        let epm2 = log.find("w25ac epm rc=").unwrap();
        let allp = log.find("w25ac all fil=").unwrap();
        let cen = log.find("w25ac done: ini=").unwrap();
        assert!(
            ini < fil
                && fil < arm2
                && arm2 < kid2
                && kid2 < xit2
                && xit2 < rec2
                && rec2 < ver2
                && ver2 < dis
                && dis < eno2
                && eno2 < reg2
                && reg2 < epm2
                && epm2 < allp
                && allp < cen,
            "acct chain wire order wrong"
        );
    }

    /// The `w25ac done` census fields parse to the measured
    /// values -- the honest per-stage tally: one of each
    /// stage mark -- with the raw log's own marker counts
    /// agreeing. A stubbed leg would zero its field.
    #[test]
    fn census_honest() {
        let log = read_anchor(CARRIER_LOG);
        let line = log
            .lines()
            .find(|l| l.contains("w25ac done: ini="))
            .unwrap_or("");
        for (name, want) in [
            ("ini=", 1u64),
            ("fil=", 1),
            ("arm=", 1),
            ("xit=", 1),
            ("rec=", 1),
            ("ver=", 1),
            ("dis=", 1),
            ("eno=", 1),
            ("reg=", 1),
            ("epm=", 1),
            ("all=", 1),
            ("xkd=", 1),
        ] {
            assert_eq!(field(line, name), want, "census field {name} != {want}");
        }
        // The persona's own accounting agrees: one line per
        // stage, zero abort marks.
        for mark in [
            "w25ac init ",
            "w25ac fil ",
            "w25ac arm ",
            "w25ax kid ",
            "w25ac xit ",
            "w25ac rec ",
            "w25ac ver ",
            "w25ac dis ",
            "w25ac eno ",
            "w25ac reg ",
            "w25ac epm ",
            "w25ac all ",
        ] {
            assert_eq!(find(&log, mark), 1, "marker count wrong: {mark}");
        }
    }

    /// The stage_span re-aim provenance this lane's census
    /// pages carried: the loader `limit:` line's Re-aim comment
    /// chain records the union ELF's measured PT_LOAD page-span
    /// demand at this tip (the band stays inside the same
    /// fence headroom the sibling re-aims set).
    #[test]
    fn stage_span_reaimed() {
        let loader = read_anchor(LOADER_RS);
        for needle in ["limit:", "Re-aim ("] {
            assert!(loader.contains(needle), "loader.rs missing {needle}");
        }
    }

    /// The lane doc carries the mechanism + the verbatim goal
    /// evidence.
    #[test]
    fn docs_hold_mechanism() {
        let doc = read_anchor(LANE_DOC);
        for needle in [
            "w25-acct",
            "acct(2)",
            "acct_v3",
            "ac_comm",
            "ac_exitcode",
            "ac_utime",
            "PR_SET_NAME",
            "ENOENT",
            "EACCES",
            "EPERM",
            "CAP_SYS_PACCT",
            "wait4",
            "w25ac all",
            "w25ax",
        ] {
            assert!(doc.contains(needle), "lane doc missing {needle}");
        }
    }

    /// Sidecar records the invocation + verdict.
    #[test]
    fn sidecar_holds_invocation() {
        let sidecar = read_anchor(SIDECAR);
        for needle in ["w25-acct", "RUNNER", "VERDICT", "run-w3-linux-guest-r2.sh"] {
            assert!(sidecar.contains(needle), "sidecar missing {needle}");
        }
    }

    /// Lane bookkeeping: END-row, sorted MODS/ROWS admits, END
    /// decl, sidecar, gitignore negation, US-ASCII.
    #[test]
    fn lane_bookkeeping() {
        let tracker = read_anchor(TRACKER);
        assert!(tracker.contains("| w25-acct |"), "TRACK-U row missing");
        let lib = read_anchor(LIB_RS);
        for needle in ["\"r_w25_acct\"", "\"| w25-acct |\"", "pub mod r_w25_acct;"] {
            assert!(lib.contains(needle), "lib.rs missing {needle}");
        }
        assert!(anchor_path(SIDECAR).exists(), "sidecar missing");
        let gitignore = read_anchor(GITIGNORE);
        assert!(
            gitignore.contains("!kernel/logs/w25-acct/**/*.log"),
            "gitignore negation missing"
        );
        for path in [
            LANE_DOC,
            SIDECAR,
            "kernel/tests/r01a-host/src/r_w25_acct.rs",
            INIT_C,
            UART_H,
            PACK_SH,
        ] {
            assert!(read_anchor(path).is_ascii(), "non-ASCII: {path}");
        }
        assert!(successor_admits("pub mod r_w25_acct;"));
        assert!(successor_admits("| w25-acct |"));
    }
}
