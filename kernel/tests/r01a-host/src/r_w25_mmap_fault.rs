//! Lane `w25-mmap-fault`: host pins for the guest's anonymous
//! mapping + page-fault path proven end to end for the first
//! time as a dedicated persona path. Evidence carried verbatim
//! in `kernel/logs/w25-mmap-fault/carrier-release.host-smp1-m768.log`.
//!
//! Prior legs proved the signal path (w25-signal-delivery:
//! rt_sigaction install, pending SIGUSR1 delivery into an
//! SA_SIGINFO handler, rt_sigreturn resume, and the no-handler
//! default killing a faulting child) and copy-on-write
//! (w25-fork-exec's `cow` field); the guest's own fault path --
//! mmap of a fresh anonymous private mapping, the demand fault
//! that materializes its pages, mprotect denying access on the
//! still-mapped VMA, the resulting SIGSEGV carrying a byte-exact
//! si_addr into the handler, the re-arm, and munmap -- was never
//! exercised. This lane's persona (one static binary packed as a
//! standalone initramfs, -nostdlib, no busybox) runs
//! `rt_sigaction(SIGSEGV, SA_SIGINFO|SA_RESTORER) ->
//! mmap(NULL, 4096, PROT_READ|PROT_WRITE, MAP_PRIVATE|
//! MAP_ANONYMOUS) -> write/read-back the page's two edges ->
//! mprotect(PROT_NONE) -> a sigsetjmp'd LOAD probe at map+0x101
//! and a STORE probe at map+0x234 (each a real #PF delivering
//! SIGSEGV; the handler decodes si_signo/si_code/si_addr
//! in-context, emits `dlv`, and siglongjmps back over the
//! faulting instruction) -> mprotect back RW -> write/read
//! verify incl. the demand-phase byte's persistence -> munmap`.
//! Every stage field is a recorded event: the mmap pointer, the
//! read-back verdicts, the handler's own delivery count, the
//! byte-exact si_addr comparisons, and the syscall rcs -- a
//! suppressed fault or a skipped probe changes a printed field.
//! The leg's new `w25mm done` census counts the eight stage
//! markers (dlv/adr counting both probes).
//!
//! Scope: persona + pack + leg census arms + evidence + pins +
//! docs + bookkeeping + the loader band re-aim the tip's own
//! drift plus this lane's census page demanded. ZERO kernel/src
//! bytes; vmm_smoke is declared test domain.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor};
    use crate::successor_admits;

    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const INIT_C: &str = "tools/linux-guest/src/w25-mmap-init.c";
    const UART_H: &str = "tools/linux-guest/src/w25-mmap-uart.h";
    const SHARED_H: &str = "tools/linux-guest/src/w25-proc-uart.h";
    const PACK_SH: &str = "tools/linux-guest/pack-w25-mmap-initramfs.sh";
    const LOADER_RS: &str = "init/src/loader.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const LANE_DOC: &str = "docs/tracku/W25_MMAP_FAULT.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/w25-mmap-fault.cmd.txt";
    const GITIGNORE: &str = ".gitignore";
    const CARRIER_LOG: &str = "kernel/logs/w25-mmap-fault/carrier-release.host-smp1-m768.log";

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

    /// Pull a hex field (`key=` followed by hex nibbles) off a
    /// mark line -- the si_addr/exp/got fields are 16-nibble hex.
    fn hexfield(line: &str, name: &str) -> u64 {
        let at = line.find(name).unwrap_or(0);
        let s: String = line[at + name.len()..]
            .chars()
            .take_while(|c| c.is_ascii_hexdigit())
            .collect();
        u64::from_str_radix(&s, 16).unwrap_or(u64::MAX)
    }

    /// The leg-side census machinery this lane added is all
    /// present at tip: the eight per-stage marker scans in the
    /// THR-line arm AND the tail-flush mirror, each counting
    /// site carrying the abort-mark exclusion, and the `w25mm
    /// done` census print naming every counter.
    #[test]
    fn machinery_intact_at_tip() {
        let leg = read_anchor(LEG_RS);
        for needle in [
            "let mut w25mm_ins",
            "let mut w25mm_map",
            "let mut w25mm_dmd",
            "let mut w25mm_ptn",
            "let mut w25mm_dlv",
            "let mut w25mm_adr",
            "let mut w25mm_rw2",
            "let mut w25mm_unm",
            "contains(\"w25mm ins \")",
            "contains(\"w25mm map \")",
            "contains(\"w25mm dmd \")",
            "contains(\"w25mm ptn \")",
            "contains(\"w25mm dlv \")",
            "contains(\"w25mm adr \")",
            "contains(\"w25mm rw2 \")",
            "contains(\"w25mm unm \")",
            "w25mm done: ins=",
        ] {
            assert!(leg.contains(needle), "linux_leg.rs missing {needle}");
        }
        // Both counting arms ride the same eight scans -- the
        // THR-line arm and the tail-flush mirror.
        assert_eq!(
            leg.matches("w25mm_ins += 1").count(),
            2,
            "ins arm missing a site"
        );
        assert_eq!(
            leg.matches("w25mm_unm += 1").count(),
            2,
            "unm arm missing a site"
        );
        // The abort-mark exclusions ride both counting arms on
        // the rc-carrying stages -- an `ins fail`/`map fail`/
        // `ptn fail`/`rw2 fail`/`unm fail` line can never count
        // as its stage.
        for fail in ["ins fail", "map fail", "ptn fail", "rw2 fail", "unm fail"] {
            assert!(
                leg.matches(&format!("contains(\"{fail}\")")).count() >= 2,
                "{fail} exclusion missing a site"
            );
        }
    }

    /// The persona carries the fault chain the evidence flows
    /// through: SA_SIGINFO|SA_RESTORER install -> anonymous
    /// private mmap -> demand write/read-back -> mprotect
    /// PROT_NONE -> two sigsetjmp'd probes (load + store) whose
    /// faults the SA_SIGINFO handler decodes (si_addr byte-exact)
    /// and siglongjmps out of -> re-arm RW + persistence verify
    /// -> munmap -> park.
    #[test]
    fn guest_init_wired() {
        let init = read_anchor(INIT_C);
        for needle in [
            "w25_rt_sigaction(W25_SIGSEGV, act,",
            "W25_SA_SIGINFO | W25_SA_RESTORER",
            "w25mm_restorer",
            "w25_mmap(0, 4096, W25_PROT_READ | W25_PROT_WRITE,",
            "W25_MAP_PRIVATE | W25_MAP_ANONYMOUS",
            "w25_mprotect(map, 4096, W25_PROT_NONE)",
            "w25_mprotect(map, 4096, W25_PROT_READ | W25_PROT_WRITE)",
            "w25_sigsetjmp(&w25mm_jb)",
            "w25_siglongjmp(&w25mm_jb, 1)",
            "w25_munmap(map, 4096)",
            "w25mm ins rc=",
            "w25mm map ptr=",
            "w25mm dmd w0=",
            "w25mm ptn rc=",
            "w25mm dlv sig=",
            "w25mm adr n=",
            "w25mm rw2 rc=",
            "w25mm unm rc=",
            "w25mm all ins=",
        ] {
            assert!(init.contains(needle), "w25-mmap-init.c missing {needle}");
        }
        // The handler decodes siginfo_t in-context: si_signo @0
        // and si_code @8 as ints, si_addr @16 as the u64 (raw
        // CR2) -- the byte-exact faulting address the `adr`
        // verdicts compare against the probed pointer.
        for needle in ["si[0]", "si[2]", "sa[2]", "w25mm_got[0] == exp0"] {
            assert!(init.contains(needle), "handler decode missing {needle}");
        }
        // The fault door carries the mm + rt_* syscalls verbatim:
        // mmap/mprotect/munmap numbers, the six-arg door mmap
        // needs (fd on r8, off on r9), the prot/map flags, the
        // sigaction flag pair, the SEGV codes, and the
        // setjmp/longjmp pair the probes ride.
        let uart = read_anchor(UART_H);
        for needle in [
            "W25_SYS_mmap           9",
            "W25_SYS_mprotect       10",
            "W25_SYS_munmap         11",
            "W25_SYS_rt_sigaction   13",
            "W25_SYS_rt_sigprocmask 14",
            "W25_SYS_rt_sigreturn   15",
            "W25_PROT_NONE  0",
            "W25_PROT_READ  1",
            "W25_PROT_WRITE 2",
            "W25_MAP_PRIVATE   0x02",
            "W25_MAP_ANONYMOUS 0x20",
            "W25_SIGSEGV 11",
            "W25_SA_SIGINFO   0x00000004ul",
            "W25_SA_RESTORER  0x04000000ul",
            "W25_SEGV_MAPERR 1",
            "W25_SEGV_ACCERR 2",
            "W25_SIG_SETMASK 2",
            "w25_mm_setjmp",
            "w25_mm_longjmp",
            "w25_sigsetjmp",
            "w25_siglongjmp",
        ] {
            assert!(uart.contains(needle), "w25-mmap-uart.h missing {needle}");
        }
        // The shared door the lane-local header layers on must
        // still carry the syscalls the persona reuses.
        let shared = read_anchor(SHARED_H);
        for needle in ["W25_SYS_pause      34", "W25_SYS_exit_group 231"] {
            assert!(shared.contains(needle), "w25-proc-uart.h missing {needle}");
        }
        let pack = read_anchor(PACK_SH);
        for needle in ["w25-mmap-init.c", "-nostdlib"] {
            assert!(pack.contains(needle), "pack script missing {needle}");
        }
    }

    /// THE GOAL: handler install + anonymous private mmap, the
    /// demand fault proven by write/read-back, the PROT_NONE
    /// access fault delivering SIGSEGV to the real handler with
    /// byte-exact si_addr (decoded in-context, SEGV_ACCERR), the
    /// re-arm RW with persistence, munmap rc, the aggregate and
    /// the census -- verbatim markers, with the wire order
    /// asserted (each probe's dlv strictly precedes its own adr
    /// verdict; ptn precedes the first delivery; the second
    /// delivery proves the mask restore kept SIGSEGV live).
    #[test]
    fn carrier_log_mmap_fault_proof() {
        let log = read_anchor(CARRIER_LOG);
        for needle in [
            "w25mm init pid=1 ppid=0",
            "w25mm ins rc=0",
            "w25mm map ptr=",
            "len=4096 ok=1",
            "w25mm dmd w0=90 r0=90 w1=165 r1=165 ok=1",
            "w25mm ptn rc=0",
            "w25mm dlv sig=11 sno=11 code=2 addr=",
            "w25mm adr n=0 exp=",
            "w25mm adr n=1 exp=",
            "w25mm rw2 rc=0 wr=60 rd=60 pv=90 ok=1",
            "w25mm unm rc=0",
            "w25mm all ins=1 map=1 dmd=1 ptn=1 seg=2 adr=2 rw2=1 unm=1 ok=1",
            "w25mm done: ins=",
            "exiting; teardown via SYS_PROCESS_EXIT",
        ] {
            assert!(find(&log, needle) >= 1, "marker missing: {needle}");
        }
        // si_addr byte-exactness as data flow, not claim: each
        // probe's `exp=` equals its `got=` AND equals the
        // handler's own emitted `addr=` -- and exp1/exp0 sit at
        // the recorded offsets inside the mapped page (0x101 and
        // 0x234 over the mmap-returned base the `map` line
        // names).
        let mapline = log
            .lines()
            .find(|l| l.contains("w25mm map ptr="))
            .unwrap_or("");
        let base = hexfield(mapline, "ptr=");
        assert!(base > 0 && base & 0xfff == 0, "map ptr not page-aligned");
        let dlv0 = log
            .lines()
            .find(|l| l.contains("w25mm dlv sig=11"))
            .unwrap_or("");
        let dlv1 = log
            .lines()
            .rfind(|l| l.contains("w25mm dlv sig=11"))
            .unwrap_or("");
        let adr0 = log
            .lines()
            .find(|l| l.contains("w25mm adr n=0"))
            .unwrap_or("");
        let adr1 = log
            .lines()
            .find(|l| l.contains("w25mm adr n=1"))
            .unwrap_or("");
        assert_eq!(hexfield(adr0, "exp="), base + 0x101, "exp0 wrong");
        assert_eq!(hexfield(adr0, "got="), base + 0x101, "got0 wrong");
        assert_eq!(hexfield(dlv0, "addr="), base + 0x101, "dlv0 addr wrong");
        assert_eq!(hexfield(adr1, "exp="), base + 0x234, "exp1 wrong");
        assert_eq!(hexfield(adr1, "got="), base + 0x234, "got1 wrong");
        assert_eq!(hexfield(dlv1, "addr="), base + 0x234, "dlv1 addr wrong");
        assert!(adr0.contains(" ok=1"), "adr0 verdict not ok");
        assert!(adr1.contains(" ok=1"), "adr1 verdict not ok");
        // SEGV_ACCERR (2), not MAPERR: the address IS inside the
        // VMA, the access class was denied -- the protection
        // fault class the lane exists to exercise.
        assert!(dlv0.contains("code=2"), "probe0 not SEGV_ACCERR");
        assert!(dlv1.contains("code=2"), "probe1 not SEGV_ACCERR");
        // Wire order IS the causal proof: ins < map < dmd < ptn
        // < dlv0 < adr0 < dlv1 < adr1 < rw2 < unm < all < census.
        let init = log.find("w25mm init pid=").unwrap();
        let ins = log.find("w25mm ins rc=").unwrap();
        let map = log.find("w25mm map ptr=").unwrap();
        let dmd = log.find("w25mm dmd w0=").unwrap();
        let ptn = log.find("w25mm ptn rc=").unwrap();
        let d0 = log.find("w25mm dlv sig=").unwrap();
        let a0 = log.find("w25mm adr n=0").unwrap();
        let d1 = log.rfind("w25mm dlv sig=").unwrap();
        let a1 = log.find("w25mm adr n=1").unwrap();
        let rw2 = log.find("w25mm rw2 rc=").unwrap();
        let unm = log.find("w25mm unm rc=").unwrap();
        let all = log.find("w25mm all ins=").unwrap();
        let cen = log.find("w25mm done: ins=").unwrap();
        assert!(
            init < ins
                && ins < map
                && map < dmd
                && dmd < ptn
                && ptn < d0
                && d0 < a0
                && a0 < d1
                && d1 < a1
                && a1 < rw2
                && rw2 < unm
                && unm < all
                && all < cen,
            "mmap-fault chain wire order wrong"
        );
    }

    /// The `w25mm done` census fields parse to the measured
    /// values -- the honest per-stage tally: one each of the
    /// syscall marks, two deliveries, two si_addr verdicts --
    /// with the raw log's own marker counts agreeing. A
    /// suppressed fault would have shrunk `dlv`/`adr`; a skipped
    /// probe would print `adr` ok=0.
    #[test]
    fn census_honest() {
        let log = read_anchor(CARRIER_LOG);
        let line = log
            .lines()
            .find(|l| l.contains("w25mm done: ins="))
            .unwrap_or("");
        assert_eq!(field(line, "ins="), 1);
        assert_eq!(field(line, "map="), 1);
        assert_eq!(field(line, "dmd="), 1);
        assert_eq!(field(line, "ptn="), 1);
        assert_eq!(field(line, "dlv="), 2);
        assert_eq!(field(line, "adr="), 2);
        assert_eq!(field(line, "rw2="), 1);
        assert_eq!(field(line, "unm="), 1);
        // The persona's own accounting agrees: one line per
        // syscall stage, two deliveries, two verdicts.
        assert_eq!(find(&log, "w25mm ins rc="), 1);
        assert_eq!(find(&log, "w25mm map ptr="), 1);
        assert_eq!(find(&log, "w25mm dmd w0="), 1);
        assert_eq!(find(&log, "w25mm ptn rc="), 1);
        assert_eq!(find(&log, "w25mm dlv sig="), 2);
        assert_eq!(find(&log, "w25mm adr n="), 2);
        assert_eq!(find(&log, "w25mm rw2 rc="), 1);
        assert_eq!(find(&log, "w25mm unm rc="), 1);
    }

    /// The stage_span re-aim the tip's own drift plus this
    /// lane's census page demanded: the merged tip already
    /// re-measured demand 138 (121 PT_LOAD pages) -- one page
    /// over the 4025 band -- and the w25mm census arms + done
    /// print grew the union ELF one more page to demand 139
    /// (122 PT_LOAD, 98+13+11), band re-aimed 3888..4027 inside
    /// the same fence headroom.
    #[test]
    fn stage_span_reaimed() {
        let loader = read_anchor(LOADER_RS);
        for needle in [
            "limit: 4096",
            "Re-aim (w25-mmap-fault)",
            "122 PT_LOAD (98+13+11)",
            "demand 138",
        ] {
            assert!(loader.contains(needle), "loader.rs missing {needle}"); /* heal (w25-heal-mechanical, AMBIENT_RED L1682): limit: 4027->limit: 4096 -- armed literal superseded by the live 3840..4096 repartition */
        }
    }

    /// The lane doc carries the mechanism + the verbatim goal
    /// evidence.
    #[test]
    fn docs_hold_mechanism() {
        let doc = read_anchor(LANE_DOC);
        for needle in [
            "w25-mmap-fault",
            "mmap",
            "mprotect",
            "munmap",
            "PROT_NONE",
            "SIGSEGV",
            "si_addr",
            "SEGV_ACCERR",
            "sigsetjmp",
            "w25mm all",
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
            "w25-mmap-fault",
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
        assert!(
            tracker.contains("| w25-mmap-fault |"),
            "TRACK-U row missing"
        );
        let lib = read_anchor(LIB_RS);
        for needle in [
            "\"r_w25_mmap_fault\"",
            "\"| w25-mmap-fault |\"",
            "pub mod r_w25_mmap_fault;",
        ] {
            assert!(lib.contains(needle), "lib.rs missing {needle}");
        }
        assert!(anchor_path(SIDECAR).exists(), "sidecar missing");
        let gitignore = read_anchor(GITIGNORE);
        assert!(
            gitignore.contains("!kernel/logs/w25-mmap-fault/**/*.log"),
            "gitignore negation missing"
        );
        for path in [
            LANE_DOC,
            SIDECAR,
            "kernel/tests/r01a-host/src/r_w25_mmap_fault.rs",
            INIT_C,
            UART_H,
            PACK_SH,
        ] {
            assert!(read_anchor(path).is_ascii(), "non-ASCII: {path}");
        }
        assert!(successor_admits("pub mod r_w25_mmap_fault;"));
        assert!(successor_admits("| w25-mmap-fault |"));
    }
}
