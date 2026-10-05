//! Lane `w25-fork-exec`: host pins for the guest
//! fork+execve+waitpid chain proven end to end as a dedicated
//! persona path, evidence carried verbatim in
//! `kernel/logs/w25-fork-exec/carrier-release.host-smp1-m768.log`.
//!
//! w25-process-lifecycle already ran fork -> execve -> waitpid
//! (xst=42); this lane's delta is what that chain never
//! measured: the exec'd second image verifies the kernel-built
//! stack frame (argc, argv strings, envp strings) BYTE-EXACT
//! in-context before exiting a status only the new image can
//! produce (90); the fork COW split is proven BOTH directions
//! (child inherits the parent's 0x1111 canary, writes 0x2222
//! into its private page, parent's post-wait read still reads
//! 0x1111 -- same virtual address, separate physical page under
//! EPT); and the post-reap wait4 returns -ECHILD verbatim,
//! proving the zombie was consumed. The pid field reads
//! identical on `frk`, `cwr`, `exe`, and `wat`: one task, two
//! images, exact exit status.
//!
//! Scope: persona pair + pack + leg census arms + evidence +
//! pins + docs + bookkeeping. ZERO kernel/src bytes; vmm_smoke
//! is declared test domain.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor};
    use crate::successor_admits;

    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const INIT_C: &str = "tools/linux-guest/src/w25-fx-init.c";
    const CHILD_C: &str = "tools/linux-guest/src/w25-fx-child.c";
    const SHARED_H: &str = "tools/linux-guest/src/w25-proc-uart.h";
    const PACK_SH: &str = "tools/linux-guest/pack-w25-forkexec-initramfs.sh";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const LANE_DOC: &str = "docs/tracku/W25_FORK_EXEC.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/w25-fork-exec.cmd.txt";
    const GITIGNORE: &str = ".gitignore";
    const CARRIER_LOG: &str = "kernel/logs/w25-fork-exec/carrier-release.host-smp1-m768.log";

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

    /// The leg-side census machinery this lane added is all
    /// present at tip: the six per-stage marker scans in the
    /// THR-line arm and the tail-flush mirror, and the `w25fx
    /// done` census print naming every counter.
    #[test]
    fn machinery_intact_at_tip() {
        let leg = read_anchor(LEG_RS);
        for needle in [
            "let mut w25fx_frk",
            "let mut w25fx_cwr",
            "let mut w25fx_exe",
            "let mut w25fx_wat",
            "let mut w25fx_ech",
            "let mut w25fx_cow",
            "contains(\"w25fx frk \")",
            "contains(\"w25fx cwr \")",
            "contains(\"w25fx exe \")",
            "contains(\"w25fx wat \")",
            "contains(\"w25fx ech \")",
            "contains(\"w25fx cow \")",
            "w25fx done: frk=",
        ] {
            assert!(leg.contains(needle), "linux_leg.rs missing {needle}");
        }
        // Both counting arms ride the same six scans -- the
        // THR-line arm and the tail-flush mirror.
        for arm in [
            "w25fx_frk += 1",
            "w25fx_cwr += 1",
            "w25fx_exe += 1",
            "w25fx_wat += 1",
            "w25fx_ech += 1",
            "w25fx_cow += 1",
        ] {
            assert_eq!(leg.matches(arm).count(), 2, "{arm} missing a site");
        }
    }

    /// The persona pair carries the chain the evidence flows
    /// through: fork -> go-pipe -> child COW write -> execve of
    /// the second binary -> parent wait4 decode -> -ECHILD
    /// re-wait -> separation read -> park. The child image
    /// verifies argc/argv/envp byte-exact off the entry stack.
    #[test]
    fn guest_init_wired() {
        let init = read_anchor(INIT_C);
        for needle in [
            "fx_canary = 0x1111",
            "fx_canary = 0x2222",
            "w25_fork()",
            "w25_execve(\"/bin/w25fxc\"",
            "w25_wait4(c, &st, 0)",
            "w25_wait4(c, &st, WNOHANG)",
            "e == -10",
            "w25fx cwr pid=",
            "w25fx frk rc=",
            "w25fx wat rc=",
            "w25fx ech rc=",
            "w25fx cow pv=",
            // Re-aim (corr-w25-fork-exec): the aggregate's stage
            // fields are derived post-corr (F-W25FX-REV-1), so the
            // literal `frk=1 cwr=1` chain is gone -- the emit still
            // opens `w25fx all frk=`; the derived-field contract is
            // pinned by r_corr_w25_fork_exec.
            "w25fx all frk=",
            "w25fz printk-mute",
        ] {
            assert!(init.contains(needle), "w25-fx-init.c missing {needle}");
        }
        // The second binary: its exe marker names pid/ppid and
        // the in-context verification of the kernel-built stack
        // (argc==3, the argv strings, both envp entries), with
        // the 90/91/92 exit-code split that makes `ex=90` on the
        // parent's side certify the whole image.
        let child = read_anchor(CHILD_C);
        for needle in [
            "w25fx exe pid=",
            "fx_streq(argv[1], \"ARGX\")",
            "fx_streq(argv[2], \"TWO=2\")",
            "W25FX_TAG=fork-exec",
            "W25FX_IDX=7",
            "argc == 3",
            "code = aok ? (eok ? 90 : 92) : 91",
            "w25_getppid()",
        ] {
            assert!(child.contains(needle), "w25-fx-child.c missing {needle}");
        }
        // The shared door must still carry the lifecycle
        // syscalls both personas use -- the rev pin on
        // w25-proc-uart.h holds it byte-identical.
        let shared = read_anchor(SHARED_H);
        for needle in [
            "W25_SYS_fork       57",
            "W25_SYS_execve     59",
            "W25_SYS_wait4      61",
            "W25_SYS_exit_group 231",
        ] {
            assert!(shared.contains(needle), "w25-proc-uart.h missing {needle}");
        }
        let pack = read_anchor(PACK_SH);
        for needle in ["w25-fx-init.c", "w25-fx-child.c", "bin/w25fxc", "-nostdlib"] {
            assert!(pack.contains(needle), "pack script missing {needle}");
        }
    }

    /// THE GOAL: parent forks, child writes its private canary,
    /// the SECOND binary runs in the same task and verifies its
    /// stack image, parent reaps status 90 verbatim, the re-wait
    /// lands -ECHILD, the parent's canary is untouched --
    /// verbatim markers, with the wire order asserted (go-pipe
    /// serializes frk < cwr; wait4 makes exe < wat).
    #[test]
    fn carrier_log_fork_exec_proof() {
        let log = read_anchor(CARRIER_LOG);
        for needle in [
            "w25fx init pid=1 ppid=0",
            "w25fx frk rc=",
            "w25fx cwr pid=",
            "ov=4369",
            "cv=8738",
            "w25fx exe pid=",
            "ppid=1",
            "argc=3",
            "aok=1",
            "eok=1",
            "w25fx wat rc=",
            "st=00005a00",
            "ex=90",
            "w25fx ech rc=-10",
            "w25fx cow pv=4369",
            "w25fx all frk=1 cwr=1 exe=1 wat=1 ech=1 cow=1 ok=1",
            "w25fx done: frk=",
            "exiting; teardown via SYS_PROCESS_EXIT",
        ] {
            assert!(find(&log, needle) >= 1, "marker missing: {needle}");
        }
        // Wire order: the go-pipe makes the parent's fork line
        // precede the child's canary write; wait4 cannot return
        // before the exec'd image exits, so `exe` strictly
        // precedes `wat`; the whole chain precedes the census.
        let frk = log.find("w25fx frk rc=").unwrap();
        let cwr = log.find("w25fx cwr pid=").unwrap();
        let exe = log.find("w25fx exe pid=").unwrap();
        let wat = log.find("w25fx wat rc=").unwrap();
        let ech = log.find("w25fx ech rc=").unwrap();
        let cow = log.find("w25fx cow pv=").unwrap();
        let all = log.find("w25fx all frk=1").unwrap();
        let cen = log.find("w25fx done: frk=").unwrap();
        assert!(
            frk < cwr && cwr < exe && exe < wat && wat < ech && ech < cow && cow < all && all < cen,
            "fork-exec chain wire order wrong"
        );
        // Pid continuity IS the in-place address-space switch:
        // the fork rc, the pre-exec write, the new image's
        // getpid, and the wait return all name the same pid.
        let fline = log
            .lines()
            .find(|l| l.contains("w25fx frk rc="))
            .unwrap_or("");
        let cpid = field(fline, "rc=");
        assert!(cpid > 1, "child pid must exceed init's 1");
        let cline = log
            .lines()
            .find(|l| l.contains("w25fx cwr pid="))
            .unwrap_or("");
        assert_eq!(field(cline, "pid="), cpid, "cwr pid != fork rc");
        let eline = log
            .lines()
            .find(|l| l.contains("w25fx exe pid="))
            .unwrap_or("");
        assert_eq!(
            field(eline, "pid="),
            cpid,
            "exe pid != fork rc: exec must keep the task"
        );
        assert!(eline.contains("ppid=1"), "exe child's ppid must name init");
        let wline = log
            .lines()
            .find(|l| l.contains("w25fx wat rc="))
            .unwrap_or("");
        assert_eq!(
            field(wline, "rc="),
            cpid,
            "wat rc != fork rc: the reaped pid must be the fork'd one"
        );
        // The exact-status proof: WIFEXITED with WEXITSTATUS 90
        // lands as 0x5a00; the exe line's own aok/eok bits say
        // the new image verified argv AND envp before exiting.
        assert!(wline.contains("st=00005a00"), "status word must be 0x5a00");
        assert!(wline.contains(" ex=90"), "WEXITSTATUS must be 90");
        assert!(eline.contains("aok=1"), "argv must verify in-image");
        assert!(eline.contains("eok=1"), "envp must verify in-image");
        // The separation read: child inherited 0x1111 (ov), wrote
        // 0x2222 (cv) into its own page; the parent's post-wait
        // value never moved.
        assert!(cline.contains("ov=4369"), "child must inherit the canary");
        assert!(cline.contains("cv=8738"), "child write must land");
        let cowline = log
            .lines()
            .find(|l| l.contains("w25fx cow pv="))
            .unwrap_or("");
        assert!(cowline.contains("pv=4369"), "parent canary must survive");
    }

    /// The `w25fx done` census fields parse to the measured
    /// values -- the honest per-stage tally: one fork mark, one
    /// COW-write mark, one exec'd-image mark, one reap mark, one
    /// ECHILD mark, one separation mark, with the raw log's own
    /// marker counts agreeing.
    #[test]
    fn census_honest() {
        let log = read_anchor(CARRIER_LOG);
        let line = log
            .lines()
            .find(|l| l.contains("w25fx done: frk="))
            .unwrap_or("");
        assert_eq!(field(line, "frk="), 1);
        assert_eq!(field(line, "cwr="), 1);
        assert_eq!(field(line, "exe="), 1);
        assert_eq!(field(line, "wat="), 1);
        assert_eq!(field(line, "ech="), 1);
        assert_eq!(field(line, "cow="), 1);
        // The persona's own accounting agrees: one line per stage
        // in the raw stream.
        assert_eq!(find(&log, "w25fx frk rc="), 1);
        assert_eq!(find(&log, "w25fx cwr pid="), 1);
        assert_eq!(find(&log, "w25fx exe pid="), 1);
        assert_eq!(find(&log, "w25fx wat rc="), 1);
        assert_eq!(find(&log, "w25fx ech rc="), 1);
        assert_eq!(find(&log, "w25fx cow pv="), 1);
    }

    /// The lane doc carries the mechanism + the verbatim goal
    /// evidence.
    #[test]
    fn docs_hold_mechanism() {
        let doc = read_anchor(LANE_DOC);
        for needle in [
            "w25-fork-exec",
            "execve",
            "wait4",
            "ECHILD",
            "w25fx all",
            "FIXED",
        ] {
            assert!(doc.contains(needle), "lane doc missing {needle}");
        }
    }

    /// Sidecar records the invocation + verdict.
    #[test]
    fn sidecar_holds_invocation() {
        let sidecar = read_anchor(SIDECAR);
        for needle in [
            "w25-fork-exec",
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
        assert!(tracker.contains("| w25-fork-exec |"), "TRACK-U row missing");
        let lib = read_anchor(LIB_RS);
        for needle in [
            "\"r_w25_fork_exec\"",
            "\"| w25-fork-exec |\"",
            "pub mod r_w25_fork_exec;",
        ] {
            assert!(lib.contains(needle), "lib.rs missing {needle}");
        }
        assert!(anchor_path(SIDECAR).exists(), "sidecar missing");
        let gitignore = read_anchor(GITIGNORE);
        assert!(
            gitignore.contains("!kernel/logs/w25-fork-exec/**/*.log"),
            "gitignore negation missing"
        );
        for path in [
            LANE_DOC,
            SIDECAR,
            "kernel/tests/r01a-host/src/r_w25_fork_exec.rs",
            INIT_C,
            CHILD_C,
            PACK_SH,
        ] {
            assert!(read_anchor(path).is_ascii(), "non-ASCII: {path}");
        }
        assert!(successor_admits("pub mod r_w25_fork_exec;"));
        assert!(successor_admits("| w25-fork-exec |"));
    }
}
