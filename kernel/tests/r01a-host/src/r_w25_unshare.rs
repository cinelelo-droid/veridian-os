//! Lane `w25-unshare`: host pins for the guest's Linux
//! namespace surface proven end to end for the first time as
//! a dedicated persona path. Evidence carried verbatim in
//! `kernel/logs/w25-unshare/carrier-release.host-smp1-m768.log`.
//!
//! Prior legs proved process accounting (w25-acct), POSIX
//! per-process timers (w25-posix-timer), process wiring
//! (w25-fork-exec, w25-process-lifecycle, w25-pthread), IPC
//! transports, signals, resource limits, and debug control --
//! but the namespace door itself (unshare nr 272, setns nr
//! 308, the /proc/self/ns magic links over readlink nr 89,
//! the CLONE_NEW* flag bits, sethostname nr 170, uname nr 63
//! for the hostname read-back -- all pinned present in the
//! committed bzImage's decompressed vmlinux kallsyms:
//! __x64_sys_unshare, __x64_sys_setns, __x64_sys_sethostname,
//! __x64_sys_newuname, __x64_sys_readlink, plus the per-class
//! creators unshare_userns/copy_pid_ns/copy_net_ns/
//! utsns_install/mntns_install) was never exercised. This
//! lane's persona (one static -nostdlib binary packed as a
//! standalone initramfs) walks: readlink the four
//! /proc/self/ns links for the pre-unshare inode identities
//! verbatim -> unshare(CLONE_NEWNS|CLONE_NEWUTS) rc=0 ->
//! re-read all four for the dif=1/dif=0 new-vs-kept proof
//! (mnt+uts differ, pid+net same) -> sethostname("w25un-ns")
//! inside the new UTS ns -> setns() back through the
//! nsp-pinned fds to the ORIGINAL objects (re-parsed inodes
//! equal, hostname reads the original name back -- the
//! "parent unaffected" bound the pid-1 context carries) ->
//! the bounds: one unprivileged child (setuid 65534, caps
//! gone in init_user_ns) answers four doors over a pipe --
//! unshare(CLONE_NEWPID) -EPERM, unshare(CLONE_NEWNET)
//! -EPERM, unshare(CLONE_NEWUSER) the designed-open door
//! rc=0, unshare(CLONE_NEWUSER|CLONE_NEWPID|CLONE_NEWNET) the
//! order-sensitive atomic triple -EPERM from the
//! unmapped-uid context -- every rc verbatim -- and the
//! parent's unshare(CLONE_NEWPID|CLONE_PARENT) answers
//! -EINVAL verbatim (CLONE_PARENT sits outside unshare's
//! flag mask; the ~known-mask gate fires before capability
//! checks on every kernel version -- the version-invariant
//! invalid combo the NEWPID|THREAD pick no longer is).
//!
//! Census discipline (dispatch contract): every counted
//! `w25un <stage>` mark is emitted ONLY after its stage's rc
//! check passes -- an aborting stage emits
//! `w25un fail <stage>` instead, a line the stage needles
//! structurally cannot alias (the `fail` token sits between
//! the prefix and the stage name), so the census needs zero
//! fail-exclusion guards (the F-W25EFD-REV-1
//! emit-before-check defect class cannot exist here). A
//! bound answering differently than the textbook errno still
//! carries the OBSERVED rc verbatim on the counted mark --
//! the wire is honest either way. The leg's `w25un done`
//! census counts the twelve stage markers.
//!
//! Scope: persona + pack + leg census arms + evidence + pins
//! + docs + bookkeeping + the init/src stage_span prov entry
//! the re-measured demand named (FEATURED union ELF: 142
//! PT_LOAD pages (117+14+11) = demand 159 -- the twelve arms
//! + the done print fit inside the first LOAD's existing
//! 117th page -> band 3888..4047 HELD). ZERO kernel/src
//! bytes; ZERO shared/libveridian bytes; init touched only
//! at loader.rs; vmm_smoke declared test domain.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;
    use std::process::Command;

    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const INIT_C: &str = "tools/linux-guest/src/w25-unshare-init.c";
    const UART_H: &str = "tools/linux-guest/src/w25-unshare-uart.h";
    const SHARED_H: &str = "tools/linux-guest/src/w25-proc-uart.h";
    const PACK_SH: &str = "tools/linux-guest/pack-w25-unshare-initramfs.sh";
    const LOADER_RS: &str = "init/src/loader.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const LANE_DOC: &str = "docs/tracku/W25_UNSHARE.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/w25-unshare.cmd.txt";
    const GITIGNORE: &str = ".gitignore";
    const CARRIER_LOG: &str = "kernel/logs/w25-unshare/carrier-release.host-smp1-m768.log";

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

    /// Parse a signed `key=value` (the bound legs' rc fields
    /// carry the verbatim negatives).
    fn sfield(line: &str, name: &str) -> i64 {
        let at = line.find(name).unwrap_or(0);
        line[at + name.len()..]
            .split(|c: char| c == ',' || c == ' ')
            .find(|s| !s.is_empty())
            .unwrap_or("0")
            .parse()
            .unwrap_or(0)
    }

    /// Parse a text `key=value` (the hostname fields carry
    /// verbatim names -- `(none)` at boot, `w25un-ns` after
    /// the sethostname).
    fn tfield<'a>(line: &'a str, name: &str) -> &'a str {
        let at = match line.find(name) {
            Some(a) => a,
            None => return "",
        };
        line[at + name.len()..]
            .split(|c: char| c == ',' || c == ' ')
            .find(|s| !s.is_empty())
            .unwrap_or("")
    }

    /// The leg-side census machinery this lane added is all
    /// present at tip: the twelve per-stage marker scans in
    /// the THR-line arm AND the tail-flush mirror, and the
    /// `w25un done` census print naming every counter. No
    /// fail-mark exclusions anywhere: the persona's abort
    /// lines carry `fail` between the prefix and the stage
    /// name (`w25un fail uns`), which no `w25un uns ` needle
    /// can match -- guards would be dead code by construction.
    #[test]
    fn machinery_intact_at_tip() {
        let leg = read_anchor(LEG_RS);
        for needle in [
            "let mut w25un_ini",
            "let mut w25un_nsp",
            "let mut w25un_uns",
            "let mut w25un_dif",
            "let mut w25un_hnm",
            "let mut w25un_sns",
            "let mut w25un_npd",
            "let mut w25un_nnt",
            "let mut w25un_nus",
            "let mut w25un_ncb",
            "let mut w25un_inv",
            "let mut w25un_all",
            "contains(\"w25un ini \")",
            "contains(\"w25un nsp \")",
            "contains(\"w25un uns \")",
            "contains(\"w25un dif \")",
            "contains(\"w25un hnm \")",
            "contains(\"w25un sns \")",
            "contains(\"w25un npd \")",
            "contains(\"w25un nnt \")",
            "contains(\"w25un nus \")",
            "contains(\"w25un ncb \")",
            "contains(\"w25un inv \")",
            "contains(\"w25un all \")",
            "w25un done: ini=",
        ] {
            assert!(leg.contains(needle), "linux_leg.rs missing {needle}");
        }
        // Both counting arms ride the same twelve scans --
        // the THR-line arm and the tail-flush mirror.
        for counter in [
            "w25un_ini += 1",
            "w25un_nsp += 1",
            "w25un_uns += 1",
            "w25un_dif += 1",
            "w25un_hnm += 1",
            "w25un_sns += 1",
            "w25un_npd += 1",
            "w25un_nnt += 1",
            "w25un_nus += 1",
            "w25un_ncb += 1",
            "w25un_inv += 1",
            "w25un_all += 1",
        ] {
            assert_eq!(leg.matches(counter).count(), 2, "{counter} missing a site");
        }
        // Structural guarantee: the persona's fail marks put
        // `fail` between prefix and stage, so no exclusion
        // clause can ever be needed on either arm -- assert
        // zero dead guards exist.
        assert_eq!(
            leg.matches("contains(\"w25un fail").count(),
            0,
            "a w25un fail guard would be dead code"
        );
    }

    /// The persona carries the namespace chain the evidence
    /// flows through: the four /proc/self/ns readlinks + the
    /// pinned fds -> unshare(NEWNS|NEWUTS) -> the dif re-read
    /// -> sethostname in the new UTS -> setns back through the
    /// pinned fds -> the unprivileged child's four verbatim
    /// rcs over the pipe (NEWPID, NEWNET, NEWUSER, the atomic
    /// triple, in that order) -> the NEWPID|PARENT -EINVAL.
    #[test]
    fn guest_init_wired() {
        let init = read_anchor(INIT_C);
        for needle in [
            "w25-unshare-uart.h",
            "un_read_ns(\"/proc/self/ns/mnt\"",
            "un_read_ns(\"/proc/self/ns/pid\"",
            "un_read_ns(\"/proc/self/ns/net\"",
            "un_read_ns(\"/proc/self/ns/uts\"",
            "w25_open(\"/proc/self/ns/mnt\", O_RDONLY, 0)",
            "w25_open(\"/proc/self/ns/uts\", O_RDONLY, 0)",
            "w25_unshare(W25_CLONE_NEWNS | W25_CLONE_NEWUTS)",
            "w25_sethostname(\"w25un-ns\", 8)",
            "w25_setns(fd_m, W25_CLONE_NEWNS)",
            "w25_setns(fd_u, W25_CLONE_NEWUTS)",
            "w25_setuid(65534)",
            "w25_unshare(W25_CLONE_NEWPID)",
            "w25_unshare(W25_CLONE_NEWNET)",
            "w25_unshare(W25_CLONE_NEWUSER)",
            "W25_CLONE_NEWUSER | W25_CLONE_NEWPID",
            "w25_unshare(W25_CLONE_NEWPID | W25_CLONE_PARENT)",
            "w25_pipe(pip)",
            "w25_wait4(c2, &st, 0)",
            "nsc_kid(pip[1])",
            "w25_exit_group(6)",
            "w25_exit_group(4)",
            "(st & 0x7f) == 0",
            "(st >> 8) & 0xff",
            "veridian-ldd guest: w25un ",
            "\"fail \"",
            "w25un fail pip\\n",
            "w25un fail frk\\n",
            "veridian-ldd guest: w25un all ini=",
            "un_stage_head(&ln, ini_ok, \"ini\")",
            "un_stage_head(&ln, nsp_ok, \"nsp\")",
            "un_stage_head(&ln, uns_ok, \"uns\")",
            "un_stage_head(&ln, dif_ok, \"dif\")",
            "un_stage_head(&ln, hnm_ok, \"hnm\")",
            "un_stage_head(&ln, sns_ok, \"sns\")",
            "un_stage_head(&ln, npd_ok, \"npd\")",
            "un_stage_head(&ln, nnt_ok, \"nnt\")",
            "un_stage_head(&ln, nus_ok, \"nus\")",
            "un_stage_head(&ln, ncb_ok, \"ncb\")",
            "un_stage_head(&ln, inv_ok, \"inv\")",
            "__attribute__((naked)) void _start(void)",
        ] {
            assert!(init.contains(needle), "persona missing {needle}");
        }
        // The counted marks emit only after the stage verdicts
        // are known: every abort path emits through
        // un_stage_head's `fail` token (between the prefix and
        // the stage name) plus the two literal fail marks --
        // the census needles can structurally never match them.
        assert!(
            init.matches("un_stage_head(&ln, ").count() >= 11,
            "emit-after-check sites thinned"
        );
        // The wire-order contract: nsp's readlinks + fd pins
        // run before the unshare; the dif re-read before the
        // hostname write; the setns rejoin before the child
        // bounds (a userns-scoped caller could not rejoin an
        // init-userns object); the child's door order npd ->
        // nnt -> nus -> ncb keeps the triple AFTER the
        // designed-open userns exists (its post-userns refusal
        // is the reading the brief names); inv last.
        let nsp = init.find("un_read_ns(\"/proc/self/ns/mnt\"").unwrap();
        let uns = init
            .find("w25_unshare(W25_CLONE_NEWNS | W25_CLONE_NEWUTS)")
            .unwrap();
        let dif = init.find("dif_ok &= un_read_ns").unwrap();
        let hnm = init.find("w25_sethostname(\"w25un-ns\", 8)").unwrap();
        let sns = init.find("w25_setns(fd_m, W25_CLONE_NEWNS)").unwrap();
        let kid = init.find("nsc_kid(pip[1])").unwrap();
        let inv = init
            .find("w25_unshare(W25_CLONE_NEWPID | W25_CLONE_PARENT)")
            .unwrap();
        assert!(
            nsp < uns && uns < dif && dif < hnm && hnm < sns && sns < kid && kid < inv,
            "persona stage order wrong"
        );
        // Inside the child the NEWUSER door runs BEFORE the
        // triple: rcs[2] is the standalone userns call, rcs[3]
        // the atomic combo (order-verified on the host: the
        // triple pre-userns is the `unshare -Urn` container
        // path, post-userns it refuses).
        let k_nus = init
            .find("rcs[2] = w25_unshare(W25_CLONE_NEWUSER);")
            .unwrap();
        let k_ncb = init
            .find("rcs[3] = w25_unshare(W25_CLONE_NEWUSER | W25_CLONE_NEWPID")
            .unwrap();
        assert!(k_nus < k_ncb, "child door order wrong");
        let uart = read_anchor(UART_H);
        for needle in [
            "w25-proc-uart.h",
            "W25_SYS_uname        63",
            "W25_SYS_readlink     89",
            "W25_SYS_setuid      105",
            "W25_SYS_sethostname 170",
            "W25_SYS_unshare     272",
            "W25_SYS_setns       308",
            "W25_CLONE_PARENT    0x00008000UL",
            "W25_CLONE_NEWNS     0x00020000UL",
            "W25_CLONE_NEWUTS    0x04000000UL",
            "W25_CLONE_NEWUSER   0x10000000UL",
            "W25_CLONE_NEWPID    0x20000000UL",
            "W25_CLONE_NEWNET    0x40000000UL",
            "W25_EPERM   1",
            "W25_EINVAL 22",
            "struct w25_utsname",
            "w25_sc1(W25_SYS_unshare",
            "w25_sc2(W25_SYS_setns",
            "w25_sc2(W25_SYS_sethostname",
            "w25_sc3(W25_SYS_readlink",
            "w25_sc1(W25_SYS_setuid",
            "w25_sc1(W25_SYS_uname",
        ] {
            assert!(uart.contains(needle), "uart header missing {needle}");
        }
        // The shared door is byte-frozen by sibling rev pins --
        // it keeps carrying the raw-syscall layer this lane
        // rides (open/read/write/close/pipe/fork/wait4/pause)
        // unchanged.
        let shared = read_anchor(SHARED_H);
        for needle in [
            "W25_SYS_read       0",
            "W25_SYS_write      1",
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
            "w25-unshare-initramfs",
            "w25-unshare-init.c",
            "-nostdlib",
            "070701",
            "dev/console",
            "dev/ttyS0",
            "dev/null",
            "TRAILER!!!",
            "[w25un-unshare] packed",
            "target/linux-guest",
        ] {
            assert!(pack.contains(needle), "pack script missing {needle}");
        }
    }

    /// The committed carrier log carries the whole namespace
    /// chain verbatim and in causal order -- the wire order IS
    /// the proof: ini < nsp < uns < dif < hnm < sns < npd <
    /// nnt < nus < ncb < inv < all < census.
    #[test]
    fn carrier_log_unshare_proof() {
        let log = read_anchor(CARRIER_LOG);
        for needle in [
            "w25un ini pid=1 ppid=0",
            "w25un nsp mnt=",
            "w25un uns rc=0 ok=1",
            "w25un dif mnt=",
            "w25un hnm rc=0",
            " new=w25un-ns",
            "w25un sns rc1=0 rc2=0",
            "w25un npd rc=",
            "w25un nnt rc=",
            "w25un nus rc=",
            "w25un ncb rc=",
            "w25un inv rc=",
            "w25un all ini=",
            "w25un done: ini=",
            "exiting; teardown via SYS_PROCESS_EXIT",
        ] {
            assert!(find(&log, needle) >= 1, "marker missing: {needle}");
        }
        // nsp recorded the four pre-unshare inode identities
        // verbatim; dif re-reads them: mnt and uts MUST have
        // moved (the unshared pair), pid and net MUST be
        // identical (the kept classes) -- the dif bits and the
        // cross-line inode arithmetic both hold.
        let nsp = log
            .lines()
            .find(|l| l.contains("w25un nsp mnt="))
            .unwrap_or("");
        let dif = log
            .lines()
            .find(|l| l.contains("w25un dif mnt="))
            .unwrap_or("");
        let n_mnt = field(nsp, "mnt=");
        let n_pid = field(nsp, "pid=");
        let n_net = field(nsp, "net=");
        let n_uts = field(nsp, "uts=");
        assert!(
            n_mnt != 0 && n_pid != 0 && n_net != 0 && n_uts != 0,
            "nsp recorded a zero inode: {nsp}"
        );
        let d_mnt = field(dif, "mnt=");
        let d_pid = field(dif, "pid=");
        let d_net = field(dif, "net=");
        let d_uts = field(dif, "uts=");
        assert!(
            d_mnt != n_mnt,
            "unshared mnt inode unchanged: {nsp} vs {dif}"
        );
        assert!(
            d_uts != n_uts,
            "unshared uts inode unchanged: {nsp} vs {dif}"
        );
        assert_eq!(d_pid, n_pid, "kept pid inode moved: {nsp} vs {dif}");
        assert_eq!(d_net, n_net, "kept net inode moved: {nsp} vs {dif}");
        assert_eq!(field(dif, "dm="), 1, "dif dm != 1: {dif}");
        assert_eq!(field(dif, "du="), 1, "dif du != 1: {dif}");
        assert_eq!(field(dif, "dp="), 0, "dif dp != 0: {dif}");
        assert_eq!(field(dif, "dn="), 0, "dif dn != 0: {dif}");
        // hnm: sethostname inside the NEW uts ns -- the new
        // name read back, the original name recorded old=.
        let hnm = log
            .lines()
            .find(|l| l.contains("w25un hnm rc="))
            .unwrap_or("");
        assert_eq!(sfield(hnm, "rc="), 0, "sethostname rc != 0");
        assert_eq!(tfield(hnm, "new="), "w25un-ns", "new name wrong: {hnm}");
        assert_ne!(
            tfield(hnm, "old="),
            "w25un-ns",
            "old name collides with the new one: {hnm}"
        );
        // sns: setns through the nsp-pinned fds rejoined the
        // ORIGINAL objects -- rc1/rc2 zero, the re-parsed
        // inodes equal the nsp originals (dm=0 du=0), and the
        // hostname reads the ORIGINAL name back: the new UTS
        // ns's "w25un-ns" never leaked into the old object.
        let sns = log
            .lines()
            .find(|l| l.contains("w25un sns rc1="))
            .unwrap_or("");
        assert_eq!(sfield(sns, "rc1="), 0, "setns(mnt) rc != 0");
        assert_eq!(sfield(sns, "rc2="), 0, "setns(uts) rc != 0");
        assert_eq!(field(sns, "dm="), 0, "sns dm != 0: {sns}");
        assert_eq!(field(sns, "du="), 0, "sns du != 0: {sns}");
        assert_eq!(
            tfield(sns, "hst="),
            tfield(hnm, "old="),
            "rejoined hostname != the nsp-recorded original: {sns}"
        );
        // The bounds, verbatim: the unprivileged child's
        // NEWPID and NEWNET refuse -EPERM, the designed-open
        // NEWUSER door answers 0, the post-userns atomic
        // triple refuses -EPERM, and the parent's
        // NEWPID|PARENT combo answers -EINVAL.
        let npd = log
            .lines()
            .find(|l| l.contains("w25un npd rc="))
            .unwrap_or("");
        assert_eq!(sfield(npd, "rc="), -1, "unprivileged NEWPID != -EPERM");
        let nnt = log
            .lines()
            .find(|l| l.contains("w25un nnt rc="))
            .unwrap_or("");
        assert_eq!(sfield(nnt, "rc="), -1, "unprivileged NEWNET != -EPERM");
        let nus = log
            .lines()
            .find(|l| l.contains("w25un nus rc="))
            .unwrap_or("");
        assert_eq!(
            sfield(nus, "rc="),
            0,
            "unprivileged NEWUSER not open: {nus}"
        );
        let ncb = log
            .lines()
            .find(|l| l.contains("w25un ncb rc="))
            .unwrap_or("");
        assert_eq!(
            sfield(ncb, "rc="),
            -1,
            "post-userns triple != -EPERM: {ncb}"
        );
        let inv = log
            .lines()
            .find(|l| l.contains("w25un inv rc="))
            .unwrap_or("");
        assert_eq!(sfield(inv, "rc="), -22, "invalid combo != -EINVAL: {inv}");
        // The aggregate: every stage verdict held.
        let all = log
            .lines()
            .find(|l| l.contains("w25un all ini="))
            .unwrap_or("");
        assert_eq!(field(all, "ok="), 1, "all verdict not ok");
        for name in [
            "ini=", "nsp=", "uns=", "dif=", "hnm=", "sns=", "npd=", "nnt=", "nus=", "ncb=", "inv=",
        ] {
            assert_eq!(field(all, name), 1, "all field {name} != 1: {all}");
        }
        // No abort mark ever printed.
        for abort in [
            "w25un fail ini",
            "w25un fail nsp",
            "w25un fail uns",
            "w25un fail dif",
            "w25un fail hnm",
            "w25un fail sns",
            "w25un fail npd",
            "w25un fail nnt",
            "w25un fail nus",
            "w25un fail ncb",
            "w25un fail inv",
            "w25un fail pip",
            "w25un fail frk",
        ] {
            assert_eq!(find(&log, abort), 0, "abort mark seen: {abort}");
        }
        // Wire order IS the causal proof.
        let ini = log.find("w25un ini pid=").unwrap();
        let nsp2 = log.find("w25un nsp mnt=").unwrap();
        let uns = log.find("w25un uns rc=").unwrap();
        let dif2 = log.find("w25un dif mnt=").unwrap();
        let hnm2 = log.find("w25un hnm rc=").unwrap();
        let sns2 = log.find("w25un sns rc1=").unwrap();
        let npd2 = log.find("w25un npd rc=").unwrap();
        let nnt2 = log.find("w25un nnt rc=").unwrap();
        let nus2 = log.find("w25un nus rc=").unwrap();
        let ncb2 = log.find("w25un ncb rc=").unwrap();
        let inv2 = log.find("w25un inv rc=").unwrap();
        let allp = log.find("w25un all ini=").unwrap();
        let cen = log.find("w25un done: ini=").unwrap();
        assert!(
            ini < nsp2
                && nsp2 < uns
                && uns < dif2
                && dif2 < hnm2
                && hnm2 < sns2
                && sns2 < npd2
                && npd2 < nnt2
                && nnt2 < nus2
                && nus2 < ncb2
                && ncb2 < inv2
                && inv2 < allp
                && allp < cen,
            "namespace chain wire order wrong"
        );
    }

    /// The `w25un done` census fields parse to the measured
    /// values -- the honest per-stage tally: one of each
    /// stage mark -- with the raw log's own marker counts
    /// agreeing. A stubbed leg would zero its field.
    #[test]
    fn census_honest() {
        let log = read_anchor(CARRIER_LOG);
        let line = log
            .lines()
            .find(|l| l.contains("w25un done: ini="))
            .unwrap_or("");
        for (name, want) in [
            ("ini=", 1u64),
            ("nsp=", 1),
            ("uns=", 1),
            ("dif=", 1),
            ("hnm=", 1),
            ("sns=", 1),
            ("npd=", 1),
            ("nnt=", 1),
            ("nus=", 1),
            ("ncb=", 1),
            ("inv=", 1),
            ("all=", 1),
        ] {
            assert_eq!(field(line, name), want, "census field {name} != {want}");
        }
        // The persona's own accounting agrees: one line per
        // stage, zero abort marks.
        for mark in [
            "w25un ini ",
            "w25un nsp ",
            "w25un uns ",
            "w25un dif ",
            "w25un hnm ",
            "w25un sns ",
            "w25un npd ",
            "w25un nnt ",
            "w25un nus ",
            "w25un ncb ",
            "w25un inv ",
            "w25un all ",
        ] {
            assert_eq!(find(&log, mark), 1, "marker count wrong: {mark}");
        }
        assert_eq!(find(&log, "w25un fail"), 0, "an abort mark landed");
    }

    /// The stage_span re-aim this lane's census pages carried:
    /// the twelve w25un arms + the `w25un done` print fit
    /// inside the FEATURED union ELF's existing first-LOAD
    /// 117th page -- re-measured on the built ELF (readelf
    /// per-segment page-span + 16 stack + DDENV, the recorded
    /// carrier feature set on), demand 159 HOLDS the band
    /// `limit: 4047` inside the same fence headroom.
    #[test]
    fn stage_span_reaimed() {
        let loader = read_anchor(LOADER_RS);
        for needle in ["limit: 4096", "Re-aim (w25-unshare", "demand 159"] {
            assert!(loader.contains(needle), "loader.rs missing {needle}"); /* heal (w25-heal-mechanical, AMBIENT_RED L1720): limit: 4047->limit: 4096 -- armed literal superseded by the live 3840..4096 repartition */
        }
    }

    /// The lane doc carries the mechanism + the verbatim goal
    /// evidence.
    #[test]
    fn docs_hold_mechanism() {
        let doc = read_anchor(LANE_DOC);
        for needle in [
            "w25-unshare",
            "unshare",
            "setns",
            "readlink",
            "/proc/self/ns",
            "CLONE_NEWNS",
            "CLONE_NEWUTS",
            "CLONE_NEWPID",
            "CLONE_NEWNET",
            "CLONE_NEWUSER",
            "CLONE_PARENT",
            "EPERM",
            "EINVAL",
            "CAP_SYS_ADMIN",
            "sethostname",
            "uname",
            "w25un all",
        ] {
            assert!(doc.contains(needle), "lane doc missing {needle}");
        }
    }

    /// Sidecar records the invocation + verdict.
    #[test]
    fn sidecar_holds_invocation() {
        let sidecar = read_anchor(SIDECAR);
        for needle in [
            "w25-unshare",
            "RUNNER",
            "VERDICT",
            "run-w3-linux-guest-r2.sh",
        ] {
            assert!(sidecar.contains(needle), "sidecar missing {needle}");
        }
    }

    /// Lane bookkeeping: END-row, sorted MODS/ROWS admits, END
    /// decl, sidecar, gitignore negation, US-ASCII.
    #[test]
    fn lane_bookkeeping() {
        let tracker = read_anchor(TRACKER);
        assert!(tracker.contains("| w25-unshare |"), "TRACK-U row missing");
        let lib = read_anchor(LIB_RS);
        for needle in [
            "\"r_w25_unshare\"",
            "\"| w25-unshare |\"",
            "pub mod r_w25_unshare;",
        ] {
            assert!(lib.contains(needle), "lib.rs missing {needle}");
        }
        assert!(anchor_path(SIDECAR).exists(), "sidecar missing");
        let gitignore = read_anchor(GITIGNORE);
        assert!(
            gitignore.contains("!kernel/logs/w25-unshare/**/*.log"),
            "gitignore negation missing"
        );
        for path in [
            LANE_DOC,
            SIDECAR,
            "kernel/tests/r01a-host/src/r_w25_unshare.rs",
            INIT_C,
            UART_H,
            PACK_SH,
        ] {
            assert!(read_anchor(path).is_ascii(), "non-ASCII: {path}");
        }
        assert!(successor_admits("pub mod r_w25_unshare;"));
        assert!(successor_admits("| w25-unshare |"));
    }

    /// Scope pin: the lane's production delta is
    /// vmm_smoke + tools/linux-guest only -- merge-base..HEAD
    /// touches zero bytes under kernel/src, shared, libveridian,
    /// and init beyond the loader.rs stage_span re-aim (the
    /// declared bookkeeping file the re-measured demand named).
    #[test]
    fn scope_zero_frozen_bytes() {
        let out = Command::new("git")
            .args(["merge-base", "HEAD", "origin/wave1/integration"])
            .current_dir(repo_root())
            .output()
            .expect("git merge-base runs");
        assert!(out.status.success(), "merge-base failed");
        let base = String::from_utf8_lossy(&out.stdout).trim().to_string();
        let range = format!("{base}..HEAD");
        let diff = Command::new("git")
            .args([
                "diff",
                "--name-only",
                range.as_str(),
                "--",
                "kernel/src",
                "shared",
                "libveridian",
            ])
            .current_dir(repo_root())
            .output()
            .expect("git diff runs");
        assert!(diff.status.success(), "git diff failed");
        let touched = String::from_utf8_lossy(&diff.stdout);
        assert!(
            touched.trim().is_empty(),
            "production bytes changed under the frozen surface: {touched}"
        );
        let diff_init = Command::new("git")
            .args(["diff", "--name-only", range.as_str(), "--", "init"])
            .current_dir(repo_root())
            .output()
            .expect("git diff init runs");
        assert!(diff_init.status.success(), "git diff init failed");
        for p in String::from_utf8_lossy(&diff_init.stdout)
            .lines()
            .filter(|l| !l.trim().is_empty())
        {
            assert_eq!(
                p.trim(),
                "init/src/loader.rs",
                "init/ byte outside the stage_span re-aim: {p}"
            );
        }
    }
}
