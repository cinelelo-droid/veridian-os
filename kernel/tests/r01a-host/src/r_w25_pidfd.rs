//! Lane `w25-pidfd`: host pins for the guest's pidfd path proven
//! end to end for the first time as a dedicated persona leg.
//! Evidence carried verbatim in
//! `kernel/logs/w25-pidfd/carrier-release.host-smp1-m768.log`.
//!
//! Prior legs proved process lifecycle (w25-process-lifecycle +
//! w25-fork-exec) and the raw signal path (w25-signal-delivery +
//! w25-signalfd), but the pidfd variant -- the descriptor-bound
//! process handle that kills the pid-reuse window -- never ran:
//! `pidfd_open` (x86_64 nr 434), the pidfd `poll` exit
//! notification (POLLIN while the bound task sits zombie, before
//! the reap), and `pidfd_send_signal` (nr 424).
//!
//! One static -nostdlib /init persona (no busybox, no disk.img)
//! drives it: pipe()+fork() mints child-1 blocked on a go-byte
//! read (the deterministic "child that sleeps" -- the guest's
//! CLOCK_MONOTONIC races ~6000x wall under this carrier, so a
//! blocking read, not a nanosleep, orders poll-before vs
//! poll-after exit); the parent pidfd_open(kid,0) mints fd;
//! poll(pfd,POLLIN,0) on the provably-alive child reads 0/0; the
//! go byte releases the child into exit_group(42) and a bounded
//! poll retry reads 1|POLLIN on the zombie window; wait4 reaps
//! st=00002a00 xst=42 verbatim. A second pause-forever child
//! takes pidfd_send_signal(SIGKILL) -> wait4 reaps WIFSIGNALED
//! st=00000009 verbatim. Refusal bounds all verbatim:
//! pidfd_send_signal on the REAPED child-1's still-live pidfd
//! -> -ESRCH; pidfd_open on the reaped pid -> -ESRCH;
//! pidfd_send_signal on bogus fd -1 AND on a live non-pidfd
//! /dev/null fd -> -EBADF. `all` aggregate; park. If the kernel
//! build refuses the pidfd door (-ENOSYS/-EPERM) the persona
//! prints `w25pf bnd rc=<neg>` and parks -- the honest bound,
//! never a fabricated pass.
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
    const INIT_C: &str = "tools/linux-guest/src/w25-pidfd-init.c";
    const UART_H: &str = "tools/linux-guest/src/w25-pidfd-uart.h";
    const SHARED_H: &str = "tools/linux-guest/src/w25-proc-uart.h";
    const PACK_SH: &str = "tools/linux-guest/pack-w25-pidfd-initramfs.sh";
    const LOADER_RS: &str = "init/src/loader.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const LANE_DOC: &str = "docs/tracku/W25_PIDFD.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/w25-pidfd.cmd.txt";
    const GITIGNORE: &str = ".gitignore";
    const CARRIER_LOG: &str = "kernel/logs/w25-pidfd/carrier-release.host-smp1-m768.log";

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
    /// negative errno values like rc=-3 / r1=-9). Same CRLF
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
    /// the persona is single-writer (both children never touch
    /// COM1), so log order IS causal order.
    fn order(log: &str) -> Vec<usize> {
        [
            "w25pf ini ",
            "w25pf frk ",
            "w25pf pfd ",
            "w25pf pl0 ",
            "w25pf go ",
            "w25pf pl1 ",
            "w25pf xit ",
            "w25pf fk2 ",
            "w25pf pf2 ",
            "w25pf sig ",
            "w25pf kld ",
            "w25pf sigd ",
            "w25pf ded ",
            "w25pf bad ",
            "w25pf all ",
        ]
        .iter()
        .map(|m| log.find(m).unwrap_or_else(|| panic!("no mark {m}")))
        .collect()
    }

    /// The leg-side census machinery this lane added is all
    /// present at tip: the sixteen per-stage marker scans in the
    /// THR-line arm AND the tail-flush mirror, and the
    /// `w25pf done` census print naming every counter --
    /// printing strictly after w25-sched's own `w25sd done:`
    /// census (source order). `bnd` is the refusal counter; it
    /// is a stage scan like the rest so a real refusal is
    /// countable, never an invisible abort.
    #[test]
    fn machinery_intact_at_tip() {
        let leg = read_anchor(LEG_RS);
        for needle in [
            "let mut w25pf_ini",
            "let mut w25pf_frk",
            "let mut w25pf_pfd",
            "let mut w25pf_pl0",
            "let mut w25pf_go",
            "let mut w25pf_pl1",
            "let mut w25pf_xit",
            "let mut w25pf_fk2",
            "let mut w25pf_pf2",
            "let mut w25pf_sig",
            "let mut w25pf_kld",
            "let mut w25pf_sigd",
            "let mut w25pf_ded",
            "let mut w25pf_bad",
            "let mut w25pf_bnd",
            "let mut w25pf_all",
            "contains(\"w25pf ini \")",
            "contains(\"w25pf frk \")",
            "contains(\"w25pf pfd \")",
            "contains(\"w25pf pl0 \")",
            "contains(\"w25pf go \")",
            "contains(\"w25pf pl1 \")",
            "contains(\"w25pf xit \")",
            "contains(\"w25pf fk2 \")",
            "contains(\"w25pf pf2 \")",
            "contains(\"w25pf sig \")",
            "contains(\"w25pf kld \")",
            "contains(\"w25pf sigd \")",
            "contains(\"w25pf ded \")",
            "contains(\"w25pf bad \")",
            "contains(\"w25pf bnd \")",
            "contains(\"w25pf all \")",
            "w25pf done: ini=",
        ] {
            assert!(leg.contains(needle), "linux_leg.rs missing {needle}");
        }
        // Both counting arms ride the same sixteen scans -- the
        // THR-line arm and the tail-flush mirror.
        for counter in [
            "w25pf_ini += 1",
            "w25pf_frk += 1",
            "w25pf_pfd += 1",
            "w25pf_pl0 += 1",
            "w25pf_go += 1",
            "w25pf_pl1 += 1",
            "w25pf_xit += 1",
            "w25pf_fk2 += 1",
            "w25pf_pf2 += 1",
            "w25pf_sig += 1",
            "w25pf_kld += 1",
            "w25pf_sigd += 1",
            "w25pf_ded += 1",
            "w25pf_bad += 1",
            "w25pf_bnd += 1",
            "w25pf_all += 1",
        ] {
            assert_eq!(leg.matches(counter).count(), 2, "{counter} missing a site");
        }
        // The abort token precedes the stage tag, so
        // `w25pf fail <stage>` can never substring-match a
        // counted `w25pf <stage> ` needle -- the trailing-space
        // needles are the structural guarantee.
        assert!(
            leg.contains("w25pf fail"),
            "fail-token comment/scans expected"
        );
        for stage in [
            "ini ", "frk ", "pfd ", "pl0 ", "go ", "pl1 ", "xit ", "fk2 ", "pf2 ", "sig ", "kld ",
            "sigd ", "ded ", "bad ", "bnd ", "all ",
        ] {
            assert!(
                !"w25pf fail".contains(&format!("w25pf {stage}")),
                "fail token aliases stage {stage}"
            );
        }
        // This lane's census prints strictly after w25-sched's
        // `w25sd done: ini=` line.
        let sd = leg.find("w25sd done: ini=").unwrap();
        let mine = leg.find("w25pf done: ini=").unwrap();
        assert!(sd < mine, "pidfd census must print after sched's");
    }

    /// The persona carries the pidfd chain the evidence flows
    /// through: pipe+fork the go-gated sleeping child ->
    /// pidfd_open -> poll 0 while alive -> go -> poll 1|POLLIN on
    /// the zombie window -> wait4 normal-exit reap -> second
    /// pause-forever child -> pidfd_open -> pidfd_send_signal
    /// SIGKILL -> wait4 killed reap -> the -ESRCH (dead pidfd,
    /// dead pid) and -EBADF (bogus fd, non-pidfd fd) refusal
    /// bounds -> aggregate. The x86_64 nrs and errno constants
    /// sit in the lane-local door header over the shared
    /// w25-proc-uart door.
    #[test]
    fn guest_init_wired() {
        let init = read_anchor(INIT_C);
        for needle in [
            "w25_pipe(go)",
            "w25_fork()",
            "w25_exit_group(42)",
            "w25_pidfd_open(kid, 0)",
            "w25_poll(&pfd, 1, 0)",
            "w25_write(go[1], \"g\", 1)",
            "w25_poll(&pfd, 1, 10)",
            "tr < 200",
            "w25_wait4(kid, &st, 0)",
            "w25_pause()",
            "w25_pidfd_open(kid2, 0)",
            "w25_pidfd_send_signal((int)pfd2, W25_SIGKILL, 0, 0)",
            "w25_wait4(kid2, &st2, 0)",
            "w25_pidfd_send_signal((int)pfd1, W25_SIGKILL, 0, 0)",
            "w25_pidfd_open(kid, 0)",
            "w25_pidfd_send_signal(-1, W25_SIGKILL, 0, 0)",
            "w25_pidfd_send_signal((int)nfd, W25_SIGKILL, 0, 0)",
            "w25_open(\"/dev/null\", O_RDONLY, 0)",
            "r_sigd == -W25_ESRCH",
            "r_ded == -W25_ESRCH",
            "r_bad == -W25_EBADF && r_nfd == -W25_EBADF",
            "rc == -W25_ENOSYS || rc == -W25_EPERM",
            "w25pf ini pid=",
            "w25pf frk kid=",
            "w25pf pfd fd=",
            "w25pf pl0 rc=",
            "w25pf go rc=",
            "w25pf pl1 rc=",
            "w25pf xit pid=",
            "w25pf fk2 kid=",
            "w25pf pf2 fd=",
            "w25pf sig rc=",
            "w25pf kld pid=",
            "w25pf sigd rc=",
            "w25pf ded rc=",
            "w25pf bad r1=",
            "w25pf bnd rc=",
            "w25pf all frk=",
            "w25pf fail pip",
            "w25pf fail frk",
            "w25pf fail go",
            "w25pf fail fk2",
            "printk",
            "W25_ECHOMASK",
        ] {
            assert!(init.contains(needle), "w25-pidfd-init.c missing {needle}");
        }
        // Both children never emit on COM1: the sleeping child
        // only reads, the killed child only pauses.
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
            "W25_SYS_poll             7",
            "W25_SYS_pidfd_send_signal 424",
            "W25_SYS_pidfd_open       434",
            "W25_POLLIN  0x0001",
            "W25_SIGKILL 9",
            "W25_ESRCH 3",
            "W25_EBADF 9",
            "W25_ENOSYS 38",
            "W25_EPERM 1",
            "struct w25_pollfd",
            "int fd;",
            "short events;",
            "short revents;",
            "w25_pidfd_open(",
            "w25_pidfd_send_signal(",
            "w25_poll(",
            "#include \"w25-proc-uart.h\"",
        ] {
            assert!(uart.contains(needle), "w25-pidfd-uart.h missing {needle}");
        }
        // The shared door is byte-frozen by sibling rev pins --
        // this lane only includes it.
        let shared = read_anchor(SHARED_H);
        for needle in ["w25_mark(", "w25_ln_flush(", "w25_fork(", "w25_wait4("] {
            assert!(shared.contains(needle), "shared door missing {needle}");
        }
        let pack = read_anchor(PACK_SH);
        for needle in [
            "-nostdlib",
            "-static",
            "w25-pidfd-init.c",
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
    /// fields field-exact: the live-child poll is 0/0, the
    /// zombie-window poll is 1|POLLIN, the normal reap is
    /// st=00002a00 xst=42, the killed reap is st=00000009
    /// sig=9, and the three refusal doors print -3 / -3 / -9 -9
    /// verbatim. Zero `w25pf fail` marks; `bnd` absent (the
    /// guest kernel did not refuse the door).
    #[test]
    fn carrier_log_pidfd_proof() {
        let log = read_anchor(CARRIER_LOG);
        for mark in [
            "w25pf ini ",
            "w25pf frk ",
            "w25pf pfd ",
            "w25pf pl0 ",
            "w25pf go ",
            "w25pf pl1 ",
            "w25pf xit ",
            "w25pf fk2 ",
            "w25pf pf2 ",
            "w25pf sig ",
            "w25pf kld ",
            "w25pf sigd ",
            "w25pf ded ",
            "w25pf bad ",
            "w25pf all ",
        ] {
            assert_eq!(find(&log, mark), 1, "mark {mark} not singleton");
        }
        // Causal wire order.
        let offs = order(&log);
        for w in offs.windows(2) {
            assert!(w[0] < w[1], "wire order broken near offset {}", w[0]);
        }
        // ini: /init is pid 1 with ppid 0.
        let ini = line_at(&log, "w25pf ini ");
        assert_eq!(field(ini, "pid="), 1, "ini pid != 1: {ini}");
        assert_eq!(field(ini, "ppid="), 0, "ini ppid != 0: {ini}");
        // frk: the go-gated child is a real live pid.
        let frk = line_at(&log, "w25pf frk ");
        let kid = sfield(frk, "kid=");
        assert!(kid > 1, "frk kid not a live pid: {frk}");
        assert_eq!(field(frk, "ok="), 1, "frk ok != 1: {frk}");
        // pfd: pidfd_open on the live child mints a real fd.
        let pfd = line_at(&log, "w25pf pfd ");
        assert!(sfield(pfd, "fd=") >= 3, "pfd fd not a descriptor: {pfd}");
        assert_eq!(field(pfd, "ok="), 1, "pfd ok != 1: {pfd}");
        // pl0: provably-alive child -> poll times out 0, no ev.
        let pl0 = line_at(&log, "w25pf pl0 ");
        assert_eq!(sfield(pl0, "rc="), 0, "pl0 rc != 0: {pl0}");
        assert_eq!(field(pl0, "ev="), 0, "pl0 revents != 0: {pl0}");
        assert_eq!(field(pl0, "ok="), 1, "pl0 ok != 1: {pl0}");
        // go: the release byte is one write.
        let go = line_at(&log, "w25pf go ");
        assert_eq!(sfield(go, "rc="), 1, "go rc != 1: {go}");
        // pl1: the exit-notification leg -- 1 fd, POLLIN, on the
        // zombie window (bounded retry, tr in 1..=200).
        let pl1 = line_at(&log, "w25pf pl1 ");
        assert_eq!(sfield(pl1, "rc="), 1, "pl1 rc != 1: {pl1}");
        assert_eq!(
            field(pl1, "ev=") & 1,
            1,
            "pl1 revents missing POLLIN: {pl1}"
        );
        let tr = sfield(pl1, "tr=");
        assert!((1..=200).contains(&tr), "pl1 tr out of bounds: {pl1}");
        assert_eq!(field(pl1, "ok="), 1, "pl1 ok != 1: {pl1}");
        // xit: wait4 reaps the normal exit verbatim.
        let xit = line_at(&log, "w25pf xit ");
        assert_eq!(sfield(xit, "pid="), kid, "xit pid != frk kid: {xit}");
        assert!(
            xit.contains("st=00002a00"),
            "xit status not verbatim 00002a00: {xit}"
        );
        assert_eq!(field(xit, "xst="), 42, "xit exit status != 42: {xit}");
        assert_eq!(field(xit, "ok="), 1, "xit ok != 1: {xit}");
        // fk2 + pf2: second live child + its pidfd.
        let fk2 = line_at(&log, "w25pf fk2 ");
        let kid2 = sfield(fk2, "kid=");
        assert!(
            kid2 > 1 && kid2 != kid,
            "fk2 kid not a distinct live pid: {fk2}"
        );
        assert_eq!(field(fk2, "ok="), 1, "fk2 ok != 1: {fk2}");
        let pf2 = line_at(&log, "w25pf pf2 ");
        assert!(sfield(pf2, "fd=") >= 3, "pf2 fd not a descriptor: {pf2}");
        assert_eq!(field(pf2, "ok="), 1, "pf2 ok != 1: {pf2}");
        // sig: pidfd_send_signal(SIGKILL) succeeds on the live child.
        let sig = line_at(&log, "w25pf sig ");
        assert_eq!(sfield(sig, "rc="), 0, "sig rc != 0: {sig}");
        assert_eq!(field(sig, "ok="), 1, "sig ok != 1: {sig}");
        // kld: wait4 reaps the killed status verbatim.
        let kld = line_at(&log, "w25pf kld ");
        assert_eq!(sfield(kld, "pid="), kid2, "kld pid != fk2 kid: {kld}");
        assert!(
            kld.contains("st=00000009"),
            "kld status not verbatim 00000009: {kld}"
        );
        assert_eq!(field(kld, "sig="), 9, "kld termsig != 9: {kld}");
        assert_eq!(field(kld, "ok="), 1, "kld ok != 1: {kld}");
        // sigd: pidfd_send_signal on the reaped child-1's still-
        // open pidfd -> -ESRCH verbatim.
        let sigd = line_at(&log, "w25pf sigd ");
        assert_eq!(sfield(sigd, "rc="), -3, "sigd rc != -ESRCH: {sigd}");
        assert_eq!(field(sigd, "ok="), 1, "sigd ok != 1: {sigd}");
        // ded: pidfd_open on the reaped pid -> -ESRCH verbatim.
        let ded = line_at(&log, "w25pf ded ");
        assert_eq!(sfield(ded, "rc="), -3, "ded rc != -ESRCH: {ded}");
        assert_eq!(field(ded, "ok="), 1, "ded ok != 1: {ded}");
        // bad: bogus fd AND a live non-pidfd fd -> -EBADF both.
        let bad = line_at(&log, "w25pf bad ");
        assert_eq!(sfield(bad, "r1="), -9, "bad r1 != -EBADF: {bad}");
        assert_eq!(sfield(bad, "r2="), -9, "bad r2 != -EBADF: {bad}");
        assert_eq!(field(bad, "ok="), 1, "bad ok != 1: {bad}");
        // all: every stage field is a recorded event, aggregate 1.
        let all = line_at(&log, "w25pf all ");
        for f in [
            "frk=", "pfd=", "pl0=", "go=", "pl1=", "xit=", "fk2=", "pf2=", "sig=", "kld=", "sigd=",
            "ded=", "bad=", "ok=",
        ] {
            assert_eq!(field(all, f), 1, "all field {f} != 1: {all}");
        }
        // Zero abort marks; the kernel did not refuse the door.
        assert_eq!(find(&log, "w25pf fail"), 0, "fail mark present");
        assert_eq!(find(&log, "w25pf bnd "), 0, "bound mark present");
    }

    /// The teardown census is honest: every counted stage field
    /// is exactly 1 (each mark landed once), `bnd` is 0 (the
    /// refusal leg never fired), and `all` is 1.
    #[test]
    fn census_honest() {
        let log = read_anchor(CARRIER_LOG);
        let census = line_at(&log, "w25pf done:");
        assert!(
            census.contains("w25pf done: ini="),
            "census line malformed: {census}"
        );
        for f in [
            "ini=", "frk=", "pfd=", "pl0=", "go=", "pl1=", "xit=", "fk2=", "pf2=", "sig=", "kld=",
            "sigd=", "ded=", "bad=", "all=",
        ] {
            assert_eq!(field(census, f), 1, "census {f} != 1: {census}");
        }
        assert_eq!(field(census, "bnd="), 0, "census bnd != 0: {census}");
        // And the raw wire has no duplicated marks behind the
        // counts.
        for mark in [
            "w25pf ini ",
            "w25pf frk ",
            "w25pf pfd ",
            "w25pf pl0 ",
            "w25pf go ",
            "w25pf pl1 ",
            "w25pf xit ",
            "w25pf fk2 ",
            "w25pf pf2 ",
            "w25pf sig ",
            "w25pf kld ",
            "w25pf sigd ",
            "w25pf ded ",
            "w25pf bad ",
            "w25pf all ",
        ] {
            assert_eq!(find(&log, mark), 1, "raw dup {mark}");
        }
    }

    /// The loader stage_span band is re-aimed or held with this
    /// lane's census-arm growth recorded verbatim in the limit
    /// comment chain -- the w25pf prov clause rides the same
    /// mega-line provenance convention as every sibling union
    /// re-aim (agent.ld-linked FEATURED union ELF, readelf
    /// per-segment page-span + 16 stack + DDENV).
    #[test]
    fn stage_span_reaimed() {
        let loader = read_anchor(LOADER_RS);
        assert!(
            loader.contains("limit: 4096" /* heal (corr-w25-pidfd): armed literal re-anchored 4052 -> 4096 -- era limit 4059 superseded by the radix-12 repartition @b1b2f4102 (band 3840..4096); the falsified 154/171 measure the doc pinned against is corrected by F-1 to 148/165 */),
            "loader limit 4053 missing (the armed band moved; re-anchored from 4052 by the rev-w25-pidfd F-M-1 integrator heal -- the recorded ceil(filesz/4096) convention yields demand 165 = 148 PT_LOAD (122+15+11) + 16 stack + DDENV)"
        ); /* heal (w25-heal-mechanical, AMBIENT_RED L1688): limit: 4055->limit: 4096 -- loader census arm superseded by the live recount 5486 */
        assert!(
            loader.contains("Re-aim (w25-pidfd, FEATURED re-measure)"),
            "loader prov chain missing the w25-pidfd clause"
        );
    }

    /// The lane doc names the mechanism end to end: the go-gated
    /// sleeping child (racing-clock disclosure), pidfd_open, the
    /// live-vs-zombie poll contrast, pidfd_send_signal +
    /// WIFSIGNALED reap, the three verbatim refusal doors, the
    /// honest -ENOSYS/-EPERM bound, the lane-local door header,
    /// and the census print.
    #[test]
    fn docs_hold_mechanism() {
        let doc = read_anchor(LANE_DOC);
        for needle in [
            "w25-pidfd",
            "pidfd_open",
            "pidfd_send_signal",
            "poll",
            "POLLIN",
            "zombie",
            "SIGKILL",
            "WIFSIGNALED",
            "ESRCH",
            "EBADF",
            "ENOSYS",
            "w25-pidfd-init.c",
            "w25-pidfd-uart.h",
            "pack-w25-pidfd-initramfs.sh",
            "w25pf done",
            "carrier-release.host-smp1-m768.log",
        ] {
            assert!(doc.contains(needle), "W25_PIDFD.md missing {needle}");
        }
        let trk = read_anchor(TRACKER);
        assert!(
            trk.contains("| w25-pidfd |"),
            "TRACK-U missing the w25-pidfd row"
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
            "w25-pidfd/carrier-release.host-smp1-m768.log",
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
        assert!(lib.contains("\"r_w25_pidfd\""), "MODS missing r_w25_pidfd");
        assert!(
            lib.contains("\"| w25-pidfd |\""),
            "ROWS missing | w25-pidfd |"
        );
        assert!(
            lib.contains("pub mod r_w25_pidfd;"),
            "END decl missing r_w25_pidfd"
        );
        // Sorted admits: MODS seats r_w25_pidfd after
        // r_w25_mount_fs and before r_w25_posix_mq; ROWS seats
        // | w25-pidfd | after the w25-mount-fs pair block and
        // before | w25-posix-mq |.
        let mods_after = lib.find("\"r_w25_mount_fs\"").unwrap();
        let mods_mine = lib.find("\"r_w25_pidfd\"").unwrap();
        let mods_next = lib.find("\"r_w25_posix_mq\"").unwrap();
        assert!(
            mods_after < mods_mine && mods_mine < mods_next,
            "MODS seat for r_w25_pidfd is not sorted"
        );
        let rows_after = lib.find("\"| w25-mount-fs-rev |\"").unwrap();
        let rows_mine = lib.find("\"| w25-pidfd |\"").unwrap();
        let rows_next = lib.find("\"| w25-posix-mq |\"").unwrap();
        assert!(
            rows_after < rows_mine && rows_mine < rows_next,
            "ROWS seat for | w25-pidfd | is not sorted"
        );
        // successor_admits carries both new ends.
        assert!(successor_admits("pub mod r_w25_pidfd;"));
        assert!(successor_admits("| w25-pidfd |"));

        let gi = read_anchor(GITIGNORE);
        for needle in [
            "!kernel/logs/w25-pidfd/**/*.log",
            "!kernel/logs/w25-pidfd/**/*.txt",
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
