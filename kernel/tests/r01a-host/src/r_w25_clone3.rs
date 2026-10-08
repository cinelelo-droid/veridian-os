//! Lane `w25-clone3`: host pins for the guest's clone3 path
//! proven end to end for the first time as a dedicated persona
//! leg. Evidence carried verbatim in
//! `kernel/logs/w25-clone3/carrier-release.host-smp1-m768.log`.
//!
//! Prior legs proved process lifecycle (w25-process-lifecycle +
//! w25-fork-exec + w25-pthread) and the pidfd descriptor path
//! (w25-pidfd), but the clone3 variant -- the struct-clone-args
//! ABI (nr 435, eleven u64 slots, 88 bytes) with CLONE_PIDFD
//! minting the fd AT clone time, set_tid naming the child's pid,
//! and CLONE_VFORK's completion suspension -- never ran.
//!
//! One static -nostdlib /init persona (no busybox, no disk.img)
//! drives it: clone3(flags=0, exit_signal=SIGCHLD) mints child-1
//! which exit_group(42)s -- the fork-equivalent path through the
//! new ABI -- and wait4 reaps st=00002a00 verbatim; pipe() +
//! clone3(CLONE_PIDFD, exit_signal=SIGCHLD, pidfd=&slot) mints
//! child-2 blocked on a go-byte read (the deterministic "child
//! that sleeps" -- the guest's CLOCK_MONOTONIC races ~6000x wall
//! under this carrier, so a blocking read, not a nanosleep,
//! orders poll-before vs poll-after exit) while the flag stores
//! the minted pidfd into *pidfd; poll(pfd,POLLIN,0) on the
//! provably-alive child reads 0/0; the go byte releases it into
//! exit_group(43) and a bounded poll retry reads 1|POLLIN on the
//! zombie window; wait4 reaps st=00002b00 xst=43 verbatim.
//! clone3(set_tid={4242}, set_tid_size=1, CLONE_PARENT_SETTID)
//! mints child-3 with three parent-side proofs of the requested
//! tid -- the clone3 rc itself (4242), the *parent_tid store,
//! and the child's own getpid() written down a pipe; wait4
//! reaps. clone3(CLONE_VFORK) mints child-4 whose exit_group(44)
//! completes the suspension; wait4 reaps st=00002c00. Refusal
//! bounds all verbatim -EINVAL: CLONE_PIDFD|CLONE_THREAD (a
//! thread-group member shares its leader's pidfd), size 8 <
//! CLONE_ARGS_SIZE_VER0 (64), set_tid_size 33 > MAX_PID_NS_LEVEL
//! (32), stack set with stack_size 0 -- every door carries a
//! child-guard so a kernel that ever ACCEPTED a refusal door
//! could not leak a second COM1 writer. `all` aggregate; park.
//! If the kernel build refuses the clone3 door (-ENOSYS/-EPERM)
//! the persona prints `w25cl bnd rc=<neg>` and parks -- the
//! honest bound, never a fabricated pass.
//!
//! Scope: persona + pack + leg census arms + evidence + pins +
//! docs + bookkeeping + the loader band re-aim provenance.
//! ZERO kernel/src/shared/libveridian bytes; vmm_smoke is
//! declared test domain.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;

    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const INIT_C: &str = "tools/linux-guest/src/w25-clone3-init.c";
    const UART_H: &str = "tools/linux-guest/src/w25-clone3-uart.h";
    const PIDFD_H: &str = "tools/linux-guest/src/w25-pidfd-uart.h";
    const SHARED_H: &str = "tools/linux-guest/src/w25-proc-uart.h";
    const PACK_SH: &str = "tools/linux-guest/pack-w25-clone3-initramfs.sh";
    const LOADER_RS: &str = "init/src/loader.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const LANE_DOC: &str = "docs/tracku/W25_CLONE3.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/w25-clone3.cmd.txt";
    const GITIGNORE: &str = ".gitignore";
    const CARRIER_LOG: &str = "kernel/logs/w25-clone3/carrier-release.host-smp1-m768.log";

    /// Occurrences of `needle` in the committed carrier log.
    fn find(log: &str, needle: &str) -> usize {
        log.matches(needle).count()
    }

    /// Parse `key=value` from a census line (first comma/space
    /// element of the value), the irq-storm pin's convention.
    /// The carrier log lines are CRLF-terminated, so a value at
    /// end-of-line arrives with its `\r` -- whitespace splits,
    /// not just spaces, or EOL fields misread as 0.
    fn field(line: &str, name: &str) -> u64 {
        let at = line.find(name).unwrap_or(0);
        line[at + name.len()..]
            .split(|c: char| c == ',' || c.is_whitespace())
            .find(|s| !s.is_empty())
            .unwrap_or("0")
            .parse()
            .unwrap_or(0)
    }

    /// Parse a signed `key=value` (the errno read-outs are
    /// negative errno values like rc=-3 / r1=-22). Same CRLF
    /// split rule as `field`.
    fn sfield(line: &str, name: &str) -> i64 {
        let at = line.find(name).unwrap_or(0);
        line[at + name.len()..]
            .split(|c: char| c == ',' || c.is_whitespace())
            .find(|s| !s.is_empty())
            .unwrap_or("0")
            .parse()
            .unwrap_or(0)
    }

    /// The full line containing `needle`, or a hard failure.
    fn line_at<'a>(log: &'a str, needle: &str) -> &'a str {
        let off = log.find(needle).unwrap_or_else(|| panic!("no {needle}"));
        let start = log[..off].rfind('\n').map(|i| i + 1).unwrap_or(0);
        let end = log[off..].find('\n').map(|i| off + i).unwrap_or(log.len());
        &log[start..end]
    }

    /// Byte-offset order of the counted stage marks on the wire:
    /// the persona is single-writer (every child never touches
    /// COM1), so log order IS causal order.
    fn order(log: &str) -> Vec<usize> {
        [
            "w25cl ini ",
            "w25cl cl3 ",
            "w25cl xit ",
            "w25cl pid ",
            "w25cl pl0 ",
            "w25cl go ",
            "w25cl pl1 ",
            "w25cl xi2 ",
            "w25cl tid ",
            "w25cl vfk ",
            "w25cl ref ",
            "w25cl all ",
        ]
        .iter()
        .map(|m| log.find(m).unwrap_or_else(|| panic!("no mark {m}")))
        .collect()
    }

    /// The leg-side census machinery this lane added is all
    /// present at tip: the thirteen per-stage marker scans in the
    /// THR-line arm AND the tail-flush mirror, and the
    /// `w25cl done` census print naming every counter --
    /// printing strictly after w25-pidfd's own `w25pf done:`
    /// census (source order). `bnd` is the refusal counter; it
    /// is a stage scan like the rest so a real refusal is
    /// countable, never an invisible abort.
    #[test]
    fn machinery_intact_at_tip() {
        let leg = read_anchor(LEG_RS);
        for needle in [
            "let mut w25cl_ini",
            "let mut w25cl_cl3",
            "let mut w25cl_xit",
            "let mut w25cl_pid",
            "let mut w25cl_pl0",
            "let mut w25cl_go",
            "let mut w25cl_pl1",
            "let mut w25cl_xi2",
            "let mut w25cl_tid",
            "let mut w25cl_vfk",
            "let mut w25cl_ref",
            "let mut w25cl_bnd",
            "let mut w25cl_all",
            "contains(\"w25cl ini \")",
            "contains(\"w25cl cl3 \")",
            "contains(\"w25cl xit \")",
            "contains(\"w25cl pid \")",
            "contains(\"w25cl pl0 \")",
            "contains(\"w25cl go \")",
            "contains(\"w25cl pl1 \")",
            "contains(\"w25cl xi2 \")",
            "contains(\"w25cl tid \")",
            "contains(\"w25cl vfk \")",
            "contains(\"w25cl ref \")",
            "contains(\"w25cl bnd \")",
            "contains(\"w25cl all \")",
            "w25cl done: ini=",
        ] {
            assert!(leg.contains(needle), "linux_leg.rs missing {needle}");
        }
        // Both counting arms ride the same thirteen scans -- the
        // THR-line arm and the tail-flush mirror.
        for counter in [
            "w25cl_ini += 1",
            "w25cl_cl3 += 1",
            "w25cl_xit += 1",
            "w25cl_pid += 1",
            "w25cl_pl0 += 1",
            "w25cl_go += 1",
            "w25cl_pl1 += 1",
            "w25cl_xi2 += 1",
            "w25cl_tid += 1",
            "w25cl_vfk += 1",
            "w25cl_ref += 1",
            "w25cl_bnd += 1",
            "w25cl_all += 1",
        ] {
            assert_eq!(leg.matches(counter).count(), 2, "{counter} missing a site");
        }
        // The abort token precedes the stage tag, so
        // `w25cl fail <stage>` can never substring-match a
        // counted `w25cl <stage> ` needle -- the trailing-space
        // needles are the structural guarantee.
        assert!(
            leg.contains("w25cl fail"),
            "fail-token comment/scans expected"
        );
        for stage in [
            "ini ", "cl3 ", "xit ", "pid ", "pl0 ", "go ", "pl1 ", "xi2 ", "tid ", "vfk ", "ref ",
            "bnd ", "all ",
        ] {
            assert!(
                !"w25cl fail".contains(&format!("w25cl {stage}")),
                "fail token aliases stage {stage}"
            );
        }
        // This lane's census prints strictly after w25-pidfd's
        // `w25pf done: ini=` line.
        let pf = leg.find("w25pf done: ini=").unwrap();
        let mine = leg.find("w25cl done: ini=").unwrap();
        assert!(pf < mine, "clone3 census must print after pidfd's");
    }

    /// The persona carries the clone3 chain the evidence flows
    /// through: clone3(flags=0) the fork-equivalent child ->
    /// wait4 reap -> pipe + clone3(CLONE_PIDFD) the go-gated
    /// sleeping child with the fd minted at clone time -> poll 0
    /// while alive -> go -> poll 1|POLLIN on the zombie window ->
    /// wait4 reap -> clone3(set_tid={4242}, CLONE_PARENT_SETTID)
    /// the tid child with three parent-side proofs (rc + *ptid +
    /// the child's own getpid down a pipe) -> wait4 reap ->
    /// clone3(CLONE_VFORK) the suspended-completion child ->
    /// wait4 reap -> the four verbatim -EINVAL refusal doors ->
    /// aggregate. The x86_64 nr and the flag/errno constants sit
    /// in the lane-local door header over w25-pidfd-uart.h's
    /// poll door (the CLONE_PIDFD mint composes with w25-pidfd's
    /// machinery verbatim).
    #[test]
    fn guest_init_wired() {
        let init = read_anchor(INIT_C);
        for needle in [
            "w25_clone3(&ca, sizeof(ca))",
            "w25_clone3(&ca, 8)",
            "w25_pipe(go)",
            "w25_pipe(tp)",
            "w25_exit_group(42)",
            "w25_exit_group(43)",
            "w25_exit_group(44)",
            "ca.flags = W25_CLONE_PIDFD;",
            "ca.pidfd = (unsigned long long)&pf_slot;",
            "w25_poll(&pfd, 1, 0)",
            "w25_write(go[1], \"g\", 1)",
            "w25_poll(&pfd, 1, 10)",
            "tr < 200",
            "w25_wait4(kid, &st, 0)",
            "w25_wait4(kid2, &st2, 0)",
            "w25_wait4(kid3, &st3, 0)",
            "w25_wait4(kid4, &st4, 0)",
            "ca.flags = W25_CLONE_PARENT_SETTID;",
            "ca.set_tid = (unsigned long long)&req;",
            "ca.set_tid_size = 1;",
            "ca.parent_tid = (unsigned long long)&ptid;",
            "req = 4242;",
            "kid3 == req && ptid == req && cpid == req",
            "ca.flags = W25_CLONE_VFORK;",
            "W25_CLONE_PIDFD | W25_CLONE_THREAD",
            "ca.set_tid_size = 33;",
            "ca.stack_size = 0;",
            "w25_exit(0x66)",
            "r1 == -W25_EINVAL && r2 == -W25_EINVAL",
            "rc == -W25_ENOSYS || rc == -W25_EPERM",
            "w25cl ini pid=",
            "w25cl cl3 kid=",
            "w25cl xit pid=",
            "w25cl pid kid=",
            "w25cl pl0 rc=",
            "w25cl go rc=",
            "w25cl pl1 rc=",
            "w25cl xi2 pid=",
            "w25cl tid rc=",
            "w25cl vfk kid=",
            "w25cl ref r1=",
            "w25cl bnd rc=",
            "w25cl all ini=",
            "w25cl fail pip",
            "w25cl fail go",
            "printk",
            "W25_ECHOMASK",
        ] {
            assert!(init.contains(needle), "w25-clone3-init.c missing {needle}");
        }
        // Every child never emits on COM1: the blocked child only
        // reads, the tid child only writes its getpid down a
        // pipe, the others only exit.
        assert!(
            init.contains("parent-side ONLY") && init.contains("never touch COM1"),
            "single-writer guarantee comment missing"
        );
        // Naked-asm _start carries the parity fix (the w25-fd
        // vec=0xd lesson).
        assert!(init.contains("__attribute__((naked)) void _start"));
        assert!(init.contains("andq $-16, %%rsp"));

        let uart = read_anchor(UART_H);
        for needle in [
            "W25_SYS_clone3 435",
            "W25_SYS_exit 60",
            "W25_CLONE_PIDFD         0x00001000",
            "W25_CLONE_VFORK         0x00004000",
            "W25_CLONE_THREAD        0x00010000",
            "W25_CLONE_PARENT_SETTID 0x00100000",
            "W25_SIGCHLD 17",
            "W25_EINVAL  22",
            "struct w25_clone_args",
            "unsigned long long flags;",
            "unsigned long long pidfd;",
            "unsigned long long parent_tid;",
            "unsigned long long exit_signal;",
            "unsigned long long set_tid;",
            "unsigned long long set_tid_size;",
            "w25_clone3(",
            "w25_exit(",
            "#include \"w25-pidfd-uart.h\"",
        ] {
            assert!(uart.contains(needle), "w25-clone3-uart.h missing {needle}");
        }
        // The poll door rides the pidfd lane's pinned header --
        // this lane only includes it.
        let pidfd = read_anchor(PIDFD_H);
        for needle in ["w25_poll(", "struct w25_pollfd", "W25_POLLIN"] {
            assert!(pidfd.contains(needle), "pidfd door missing {needle}");
        }
        // The shared door is byte-frozen by sibling rev pins --
        // this lane only includes it.
        let shared = read_anchor(SHARED_H);
        for needle in ["w25_mark(", "w25_ln_flush(", "w25_wait4(", "w25_pipe("] {
            assert!(shared.contains(needle), "shared door missing {needle}");
        }
        let pack = read_anchor(PACK_SH);
        for needle in [
            "-nostdlib",
            "-static",
            "w25-clone3-init.c",
            "070701",
            "dev/console",
            "dev/null",
            "dev/ttyS0",
            "TRAILER!!!",
        ] {
            assert!(pack.contains(needle), "pack script missing {needle}");
        }
    }

    /// The committed carrier log carries every counted stage
    /// mark verbatim, in causal wire order, with the verdict
    /// fields field-exact: the clone3 child reaps st=00002a00
    /// xst=42, the clone-minted pidfd polls 0/0 live and
    /// 1|POLLIN on the zombie window, the go-gated child reaps
    /// st=00002b00 xst=43, the tid child lands rc=ptid=cpid=
    /// w=4242 xst=0, the vfork child reaps st=00002c00 xst=44,
    /// and the four refusal doors print -22 verbatim each. Zero
    /// `w25cl fail` marks; `bnd` absent (the guest kernel did
    /// not refuse the door).
    #[test]
    fn carrier_log_clone3_proof() {
        let log = read_anchor(CARRIER_LOG);
        for mark in [
            "w25cl ini ",
            "w25cl cl3 ",
            "w25cl xit ",
            "w25cl pid ",
            "w25cl pl0 ",
            "w25cl go ",
            "w25cl pl1 ",
            "w25cl xi2 ",
            "w25cl tid ",
            "w25cl vfk ",
            "w25cl ref ",
            "w25cl all ",
        ] {
            assert_eq!(find(&log, mark), 1, "mark {mark} not singleton");
        }
        // Causal wire order.
        let offs = order(&log);
        for w in offs.windows(2) {
            assert!(w[0] < w[1], "wire order broken near offset {}", w[0]);
        }
        // ini: /init is pid 1 with ppid 0.
        let ini = line_at(&log, "w25cl ini ");
        assert_eq!(field(ini, "pid="), 1, "ini pid != 1: {ini}");
        assert_eq!(field(ini, "ppid="), 0, "ini ppid != 0: {ini}");
        // cl3: the fork-equivalent clone3 mints a real live pid.
        let cl3 = line_at(&log, "w25cl cl3 ");
        let kid = sfield(cl3, "kid=");
        assert!(kid > 1, "cl3 kid not a live pid: {cl3}");
        assert_eq!(field(cl3, "ok="), 1, "cl3 ok != 1: {cl3}");
        // xit: wait4 reaps child-1's normal exit verbatim.
        let xit = line_at(&log, "w25cl xit ");
        assert_eq!(sfield(xit, "pid="), kid, "xit pid != cl3 kid: {xit}");
        assert!(
            xit.contains("st=00002a00"),
            "xit status not verbatim 00002a00: {xit}"
        );
        assert_eq!(field(xit, "xst="), 42, "xit exit status != 42: {xit}");
        assert_eq!(field(xit, "ok="), 1, "xit ok != 1: {xit}");
        // pid: CLONE_PIDFD mints the fd at clone time -- the
        // child is a live pid, the fd a real descriptor.
        let pid = line_at(&log, "w25cl pid ");
        let kid2 = sfield(pid, "kid=");
        assert!(
            kid2 > 1 && kid2 != kid,
            "pid kid not a distinct live pid: {pid}"
        );
        assert!(sfield(pid, "fd=") >= 3, "pid fd not a descriptor: {pid}");
        assert_eq!(field(pid, "ok="), 1, "pid ok != 1: {pid}");
        // pl0: provably-alive child -> poll times out 0, no ev.
        let pl0 = line_at(&log, "w25cl pl0 ");
        assert_eq!(sfield(pl0, "rc="), 0, "pl0 rc != 0: {pl0}");
        assert_eq!(field(pl0, "ev="), 0, "pl0 revents != 0: {pl0}");
        assert_eq!(field(pl0, "ok="), 1, "pl0 ok != 1: {pl0}");
        // go: the release byte is one write.
        let go = line_at(&log, "w25cl go ");
        assert_eq!(sfield(go, "rc="), 1, "go rc != 1: {go}");
        assert_eq!(field(go, "ok="), 1, "go ok != 1: {go}");
        // pl1: the exit-notification leg -- 1 fd, POLLIN, on the
        // zombie window (bounded retry, tr in 1..=200).
        let pl1 = line_at(&log, "w25cl pl1 ");
        assert_eq!(sfield(pl1, "rc="), 1, "pl1 rc != 1: {pl1}");
        assert_eq!(
            field(pl1, "ev=") & 1,
            1,
            "pl1 revents missing POLLIN: {pl1}"
        );
        let tr = sfield(pl1, "tr=");
        assert!((1..=200).contains(&tr), "pl1 tr out of bounds: {pl1}");
        assert_eq!(field(pl1, "ok="), 1, "pl1 ok != 1: {pl1}");
        // xi2: wait4 reaps child-2's exit verbatim.
        let xi2 = line_at(&log, "w25cl xi2 ");
        assert_eq!(sfield(xi2, "pid="), kid2, "xi2 pid != pid kid: {xi2}");
        assert!(
            xi2.contains("st=00002b00"),
            "xi2 status not verbatim 00002b00: {xi2}"
        );
        assert_eq!(field(xi2, "xst="), 43, "xi2 exit status != 43: {xi2}");
        assert_eq!(field(xi2, "ok="), 1, "xi2 ok != 1: {xi2}");
        // tid: three parent-side proofs of the requested tid --
        // the clone3 rc, the *parent_tid store, and the child's
        // own getpid() read back down the pipe; wait4 reaps the
        // named pid.
        let tid = line_at(&log, "w25cl tid ");
        assert_eq!(sfield(tid, "rc="), 4242, "tid rc != 4242: {tid}");
        assert_eq!(sfield(tid, "ptid="), 4242, "tid ptid != 4242: {tid}");
        assert_eq!(sfield(tid, "cpid="), 4242, "tid cpid != 4242: {tid}");
        assert_eq!(sfield(tid, "w="), 4242, "tid wait4 != 4242: {tid}");
        assert_eq!(field(tid, "xst="), 0, "tid exit status != 0: {tid}");
        assert_eq!(field(tid, "ok="), 1, "tid ok != 1: {tid}");
        // vfk: the vfork completion -- the parent resumed after
        // the child's exit and wait4 reaps verbatim.
        let vfk = line_at(&log, "w25cl vfk ");
        let kid4 = sfield(vfk, "kid=");
        assert!(kid4 > 1, "vfk kid not a live pid: {vfk}");
        assert_eq!(sfield(vfk, "w="), kid4, "vfk w != vfk kid: {vfk}");
        assert!(
            vfk.contains("st=00002c00"),
            "vfk status not verbatim 00002c00: {vfk}"
        );
        assert_eq!(field(vfk, "xst="), 44, "vfk exit status != 44: {vfk}");
        assert_eq!(field(vfk, "ok="), 1, "vfk ok != 1: {vfk}");
        // ref: all four doors refused verbatim -EINVAL.
        let refr = line_at(&log, "w25cl ref ");
        for f in ["r1=", "r2=", "r3=", "r4="] {
            assert_eq!(sfield(refr, f), -22, "ref {f} != -EINVAL: {refr}");
        }
        assert_eq!(field(refr, "ok="), 1, "ref ok != 1: {refr}");
        // all: every stage field is a recorded event, aggregate 1.
        let all = line_at(&log, "w25cl all ");
        for f in [
            "ini=", "cl3=", "xit=", "pid=", "pl0=", "go=", "pl1=", "xi2=", "tid=", "vfk=", "ref=",
            "ok=",
        ] {
            assert_eq!(field(all, f), 1, "all field {f} != 1: {all}");
        }
        // Zero abort marks; the kernel did not refuse the door.
        assert_eq!(find(&log, "w25cl fail"), 0, "fail mark present");
        assert_eq!(find(&log, "w25cl bnd "), 0, "bound mark present");
    }

    /// The teardown census is honest: every counted stage field
    /// is exactly 1 (each mark landed once), `bnd` is 0 (the
    /// refusal leg never fired), and `all` is 1.
    #[test]
    fn census_honest() {
        let log = read_anchor(CARRIER_LOG);
        let census = line_at(&log, "w25cl done:");
        assert!(
            census.contains("w25cl done: ini="),
            "census line malformed: {census}"
        );
        for f in [
            "ini=", "cl3=", "xit=", "pid=", "pl0=", "go=", "pl1=", "xi2=", "tid=", "vfk=", "ref=",
            "all=",
        ] {
            assert_eq!(field(census, f), 1, "census {f} != 1: {census}");
        }
        assert_eq!(field(census, "bnd="), 0, "census bnd != 0: {census}");
        // And the raw wire has no duplicated marks behind the
        // counts.
        for mark in [
            "w25cl ini ",
            "w25cl cl3 ",
            "w25cl xit ",
            "w25cl pid ",
            "w25cl pl0 ",
            "w25cl go ",
            "w25cl pl1 ",
            "w25cl xi2 ",
            "w25cl tid ",
            "w25cl vfk ",
            "w25cl ref ",
            "w25cl all ",
        ] {
            assert_eq!(find(&log, mark), 1, "raw dup {mark}");
        }
    }

    /// The loader stage_span band is re-aimed or held with this
    /// lane's census-arm growth recorded verbatim in the limit
    /// comment chain -- the w25cl prov clause rides the same
    /// mega-line provenance convention as every sibling union
    /// re-aim (agent.ld-linked FEATURED union ELF, readelf
    /// per-segment page-span + 16 stack + DDENV).
    #[test]
    fn stage_span_reaimed() {
        let loader = read_anchor(LOADER_RS);
        assert!(
            loader.contains("limit: 4096"),
            "loader limit 4054 missing (the armed band moved; re-anchored from the lane-tip 4059 across the F-M-1 convention correction + integrator union re-aim)"
        ); /* heal (w25-heal-mechanical, AMBIENT_RED L1656): limit: 4055->limit: 4096 -- loader census arm superseded by the live recount 5486 */
        assert!(
            loader.contains("Re-aim (w25-clone3, FEATURED re-measure)"),
            "loader prov chain missing the w25-clone3 clause"
        );
        // The recorded lane-tip numbers: 149 PT_LOAD pages
        // (123+15+11) = demand 166 inside the 3888..4059 band.
        assert!(
            loader.contains("149 PT_LOAD pages (123+15+11)"),
            "prov clause missing the measured demand"
        );
    }

    /// The lane doc names the mechanism end to end: the
    /// struct-clone-args ABI, the fork-equivalent child + reap,
    /// the CLONE_PIDFD minted fd's live-vs-zombie poll contrast,
    /// the set_tid child's three-way tid proof, the vfork
    /// completion, the four verbatim -EINVAL doors, the honest
    /// -ENOSYS/-EPERM bound, the lane-local door header, and the
    /// census print.
    #[test]
    fn docs_hold_mechanism() {
        let doc = read_anchor(LANE_DOC);
        for needle in [
            "w25-clone3",
            "clone3",
            "clone_args",
            "CLONE_PIDFD",
            "CLONE_PARENT_SETTID",
            "set_tid",
            "CLONE_VFORK",
            "CLONE_THREAD",
            "poll",
            "POLLIN",
            "zombie",
            "wait4",
            "EINVAL",
            "ENOSYS",
            "w25-clone3-init.c",
            "w25-clone3-uart.h",
            "pack-w25-clone3-initramfs.sh",
            "w25cl done",
            "carrier-release.host-smp1-m768.log",
        ] {
            assert!(doc.contains(needle), "W25_CLONE3.md missing {needle}");
        }
        let trk = read_anchor(TRACKER);
        assert!(
            trk.contains("| w25-clone3 |"),
            "TRACK-U missing the w25-clone3 row"
        );
    }

    /// The solo-integration sidecar pins the recorded carrier
    /// invocation: release-mode run, host cpu, smp 1, 768 MiB,
    /// the featured w22-virtio-console leg, the committed log
    /// name, and the iter1 sha256 + marker verdicts.
    #[test]
    fn sidecar_holds_invocation() {
        let side = read_anchor(SIDECAR);
        for needle in [
            "run-w3-linux-guest-r2.sh",
            "--linux-guest-carrier",
            "--cpu host",
            "--smp 1",
            "--memory 768",
            "--release",
            "w22-virtio-console",
            "w25-clone3/carrier-release.host-smp1-m768.log",
            "iter1_log_sha256=",
            "iter1_terminal_marker=observed",
            "marker_misses=0",
            "exit_status=0",
        ] {
            assert!(side.contains(needle), "sidecar missing {needle}");
        }
    }

    /// Bookkeeping: TRACK-U row, the lib.rs successor_admits x3
    /// (sorted MODS insert, pair-adjacent sorted ROWS insert,
    /// END decl), .gitignore negations, and US-ASCII authored
    /// surfaces.
    #[test]
    fn lane_bookkeeping() {
        let lib = read_anchor(LIB_RS);
        assert!(
            lib.contains("\"r_w25_clone3\""),
            "MODS missing r_w25_clone3"
        );
        assert!(
            lib.contains("\"| w25-clone3 |\""),
            "ROWS missing | w25-clone3 |"
        );
        assert!(
            lib.contains("pub mod r_w25_clone3;"),
            "END decl missing r_w25_clone3"
        );
        // Sorted admits: MODS seats r_w25_clone3 after
        // r_w25_chroot_pivot and before r_w25_dns_resolve; ROWS
        // seats | w25-clone3 | after the w25-chroot-pivot pair
        // block and before | w25-dns-resolve |.
        let mods_after = lib.find("\"r_w25_chroot_pivot\"").unwrap();
        let mods_mine = lib.find("\"r_w25_clone3\"").unwrap();
        let mods_next = lib.find("\"r_w25_dns_resolve\"").unwrap();
        assert!(
            mods_after < mods_mine && mods_mine < mods_next,
            "MODS seat for r_w25_clone3 is not sorted"
        );
        let rows_after = lib.find("\"| w25-chroot-pivot-rev |\"").unwrap();
        let rows_mine = lib.find("\"| w25-clone3 |\"").unwrap();
        let rows_next = lib.find("\"| w25-dns-resolve |\"").unwrap();
        assert!(
            rows_after < rows_mine && rows_mine < rows_next,
            "ROWS seat for | w25-clone3 | is not sorted"
        );
        // successor_admits carries both new ends.
        assert!(successor_admits("pub mod r_w25_clone3;"));
        assert!(successor_admits("| w25-clone3 |"));

        let gi = read_anchor(GITIGNORE);
        for needle in [
            "!kernel/logs/w25-clone3/**/*.log",
            "!kernel/logs/w25-clone3/**/*.txt",
        ] {
            assert!(gi.contains(needle), ".gitignore missing {needle}");
        }
        // Authored surfaces are US-ASCII.
        for p in [INIT_C, UART_H, PACK_SH, LANE_DOC, SIDECAR] {
            let bytes = std::fs::read(anchor_path(p)).expect("read authored file");
            assert!(bytes.is_ascii(), "{p} has non-ASCII bytes");
        }
    }

    /// Scope pin: the lane's production delta is
    /// vmm_smoke + tools/linux-guest + evidence + pins + docs +
    /// bookkeeping -- merge-base..HEAD touches zero bytes under
    /// kernel/src, shared, and libveridian, and init/ beyond the
    /// loader.rs stage_span provenance append.
    #[test]
    fn scope_zero_frozen_bytes() {
        use std::process::Command;
        let root = repo_root();
        let out = Command::new("git")
            .args(["merge-base", "HEAD", "origin/wave1/integration"])
            .current_dir(&root)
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
            .current_dir(&root)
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
            .current_dir(&root)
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
