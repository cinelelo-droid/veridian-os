//! Lane `rev-w25-ptrace`: the hostile independent review of
//! `w25-ptrace` (impl merged into `wave1/integration` at
//! `dba411232` -- merge parents `4fc4e7a4d` / `d0e5c6f84`;
//! review cut from the same tip `dba411232`, so every anchor
//! below is verified against the exact tree the merge
//! produced). Verdict: **REVISE** -- 0 critical / 0 major /
//! 1 minor / 5 notes. Review doc
//! `docs/reviews/REVIEW-W25-PTRACE.md`; evidence
//! `kernel/logs/rev-w25-ptrace/`.
//!
//! Green re-derivation pins re-parse the committed carrier
//! verbatim: carrier identity (sha256 `0fd6d0c3..30ea1be3`,
//! 122,146 lines, clean SYS_PROCESS_EXIT teardown as the
//! last line), the full eighteen-mark chain plus the
//! `w25pt done` census at the carrier's own line numbers
//! (:46625/:48891/:50464/:52688/:55551/:58088/:59249/:60758/
//! :62395/:63579/:64841/:66593/:68285/:69415/:71758/:72941/
//! :74123/:77551/:122138), the wire order
//! init<xtme<tme<pek<pok<grg<cnt<xit<obs<esx<xlup<att<stp
//! <rat<dtc<esr<epm<all<census, the census recount (each of
//! the 18 fields == its raw mark count, 1 each), the decode
//! arithmetic (st=0x137f -> stopped sig=19, st=0x057f ->
//! stopped sig=5 SIGTRAP, st=0x0700 -> xst=7, st=0x0600 ->
//! xst=6, esx/esr rc=-3 = -ESRCH, epm rc=-1 = -EPERM, the
//! canary `a=0x405000 v=0x50ba5ec0ffee1122` byte-exact at
//! the ELF's `w25_canary` symbol and the poke word
//! `w=rb=obs v=0xdead5eedc0de7744` byte-exact at all three
//! observers, `rip=0x4014f2` inside the persona .text and
//! `orx=62` = the kill nr), the persona ABI (x86_64 syscall
//! nrs 101/61/62/57/22/35/39/231, PTRACE_* op numbers,
//! SIGTRAP=5/SIGSTOP=19, EPERM=1/ESRCH=3, the real 216-byte
//! user_regs_struct mirror with orig_rax@120/rip@128/
//! cs@136), the emit-after-check contract on every counted
//! stage (fail marks ride `w25pt fail <stage>`/`w25px fail
//! <stage>` -- `fail` between prefix and stage), the
//! rat-leg re-attach sequencing (wait4 consumes the stop
//! notification before the second DETACH), the merge-scope
//! diff (thirteen files, zero kernel/src/shared/libveridian
//! bytes), the stage_span chain (FEATURED union ELF
//! re-measured: 139 PT_LOAD = 114+14+11, demand 156, live
//! `limit: 4044`, ELF sha256 `776698eb..` byte-identical to
//! the recorded build), the persona+pack byte-identical
//! rebuild (init `3bb001d3..`, cpio `50718a41..`), and the
//! foreign-census inertness (every sibling persona-mark
//! census prints all-zero on this wire).
//!
//! Six `defect_*` pins assert the corrected states and stay
//! expected-red until a corr lane heals the surfaces:
//!
//! - `defect_m_w25pt_rev1_census_ini_all_alias_pthread` --
//!   the census `ini`/`all` arms' needles (`w25pt init `,
//!   `w25pt all `) match the committed w25-pthread persona's
//!   emit literals verbatim (`w25pt init pid=` :453,
//!   `w25pt all map=` :759) -- a pthread-persona carrier
//!   under this union leg feeds ini=1+all=1 on the ptrace
//!   census: 2 of 18 arms not lane-distinct (the
//!   foreign-census-falsification class). The recorded run
//!   is honest (single-persona boot); the machinery defect
//!   is real and runnable. FIXED: every `w25pt`/`w25px`
//!   census needle matches no committed foreign-persona
//!   emitter literal.
//! - `defect_n_w25pt_rev2_torn_hush_mark_undisclosed` --
//!   the uncounted hush chain's FIRST mark landed torn at
//!   carrier :43184 (`[guest] ?veridian-ldd guest:e w25ncz
//!   prhintk-omute  rc=1w` -- prefix shredded to `w25ncz`)
//!   and is undisclosed on every surface: the sidecar
//!   enumerates only :44356/:45345, the doc names no hush
//!   marks, the TRACK-U row names none. rc=1 legible = the
//!   mute landed; the defect is disclosure, not proof --
//!   identical class to F-W25MSQ-REV-1. FIXED: the sidecar,
//!   doc, and TRACK-U row enumerate the full three-mark
//!   chain (printk-mute :43184 -> echo-off :44356 ->
//!   mounts :45345) with :43184's mangled wire form
//!   recorded verbatim.
//! - `defect_n_w25pt_rev3_att_gate_accepts_any_sig` --
//!   `att_ok = rc == 0 && stopped && sig != 0` (init.c :505)
//!   passes on ANY nonzero stop signal while the doc and
//!   TRACK-U claim the group-stop notification sig=19
//!   (SIGSTOP); `tme` pins `sig == W25_SIGSTOP` and `stp`
//!   pins `sig == W25_SIGTRAP` -- `att` is the only
//!   signal-decode leg that does not pin its signal. The
//!   wire shows sig=19 verbatim so the claim holds on the
//!   evidence; the gate is weaker than it. FIXED: `att_ok`
//!   requires the stop signal to equal SIGSTOP.
//! - `defect_n_w25pt_rev4_lup_bound_literal_ungated` --
//!   `w25px lup`'s ` it=50` is a literal beside the live
//!   `pid=` field while the loop it describes is a separate
//!   `i < 50` statement (init.c :219/:222): the only
//!   numeric field on the wire no runtime check ties to the
//!   measured quantity -- a bound edit silently falsifies
//!   the mark. FIXED: the `it=` field is emitted from the
//!   loop bound (or dropped).
//! - `defect_n_w25pt_rev5_sidecar_ptload_figures_stale` --
//!   the sidecar records "0x70000 -> 114 + 0xd7c0 -> 14 +
//!   0xa958 -> 11" on the run-root ELF whose sha it also
//!   records; that ELF rebuilt byte-identically here
//!   (sha256 `776698eb..`) shows real memsz 0x72000 /
//!   0xd998 / 0xa958, and 0x70000 spans 112 pages not 114.
//!   Totals/sha/demand/limit all correct; the recorded
//!   intermediates are stale. FIXED: the sidecar records
//!   the real figures.
//! - `defect_n_w25pt_rev6_unexercised_surface_unnamed` --
//!   negative space: PEEKTEXT/POKEDATA/PEEKUSER/POKEUSER,
//!   SETREGS (register write never proven -- GETREGS is
//!   read-only), GETFPREGS, GETSIGINFO/SETSIGINFO,
//!   resume-time signal injection (data != 0 never sent),
//!   the SYSCALL/SYSGOOD/SYSEMU stops, the
//!   SEIZE/INTERRUPT/LISTEN family and PTRACE_O_* event
//!   stops, the -EIO unmapped-peek door, and GETREGS on a
//!   running tracee never run; no surface over-claims the
//!   coverage -- the gap is implicit rather than named.
//!   FIXED: the lane doc enumerates the unexercised ops
//!   surface verbatim.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;
    use std::process::Command;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_rev_w25_ptrace.rs";
    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const INIT_C: &str = "tools/linux-guest/src/w25-ptrace-init.c";
    const UART_H: &str = "tools/linux-guest/src/w25-ptrace-uart.h";
    const PACK_SH: &str = "tools/linux-guest/pack-w25-ptrace-initramfs.sh";
    const LOADER_RS: &str = "init/src/loader.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const LANE_DOC: &str = "docs/tracku/W25_PTRACE.md";
    const LANE_SIDECAR: &str = "kernel/logs/solo-integration/w25-ptrace.cmd.txt";
    const IMPL_PIN: &str = "kernel/tests/r01a-host/src/r_w25_ptrace.rs";
    const REVIEW_DOC: &str = "docs/reviews/REVIEW-W25-PTRACE.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/rev-w25-ptrace.cmd.txt";
    const GITIGNORE: &str = ".gitignore";
    const LOG: &str = "kernel/logs/w25-ptrace/carrier-release.host-smp1-m768.log";
    const LOG_CMD: &str = "kernel/logs/w25-ptrace/carrier-release.host-smp1-m768.cmd.txt";
    const EVIDENCE: &str = "kernel/logs/rev-w25-ptrace/evidence-slices.log";
    const AUDIT: &str = "kernel/logs/rev-w25-ptrace/source-audit.log";
    const DIFF: &str = "kernel/logs/rev-w25-ptrace/suite-failed-diff.txt";

    /// The merge this lane reviews.
    const MERGE: &str = "dba411232";

    /// 0-based line index of `needle`'s first hit in `src`.
    fn line_idx(src: &str, needle: &str) -> usize {
        src.lines()
            .position(|l| l.contains(needle))
            .unwrap_or_else(|| panic!("needle missing: {needle}"))
    }

    /// The 1-based-numbered line of `src` (the carrier's own
    /// numbering).
    fn line_at<'a>(src: &'a str, n: usize) -> &'a str {
        src.lines()
            .nth(n - 1)
            .unwrap_or_else(|| panic!("line {n} missing"))
    }

    /// sha256sum of a repo-root-relative file.
    fn sha256_of(path: &str) -> String {
        let out = Command::new("sha256sum")
            .arg(repo_root().join(path))
            .output()
            .expect("sha256sum runs");
        String::from_utf8_lossy(&out.stdout)
            .split_whitespace()
            .next()
            .unwrap_or("")
            .to_string()
    }

    /// `git <args>` at the repo root -> stdout.
    fn git_out(args: &[&str]) -> String {
        let out = Command::new("git")
            .args(args)
            .current_dir(repo_root())
            .output()
            .expect("git runs");
        assert!(out.status.success(), "git {args:?} failed");
        String::from_utf8_lossy(&out.stdout).to_string()
    }

    /// Parse a signed `key=value` (esx/esr/epm carry negative
    /// rcs verbatim).
    fn sfield(line: &str, name: &str) -> i64 {
        let at = line.find(name).unwrap_or(0);
        line[at + name.len()..]
            .split(|c: char| c == ',' || c == ' ')
            .find(|s| !s.is_empty())
            .unwrap_or("0")
            .parse()
            .unwrap_or(0)
    }

    /// The single TRACK-U row naming `label` (e.g.
    /// `| w25-ptrace |`), or an empty string.
    fn tracker_row(tracker: &str, label: &str) -> String {
        tracker
            .lines()
            .find(|l| l.trim_start().starts_with(label))
            .unwrap_or("")
            .to_string()
    }

    /// The live `limit: <N>` literal on the vmm_smoke
    /// stage_span spec (the `base: 3840` spec's own row) --
    /// extracted, never quoted, so the semantic obligation
    /// survives any later union re-aim.
    fn live_stage_span_limit(loader: &str) -> String {
        let base = line_idx(loader, "base: 3840");
        loader
            .lines()
            .skip(base)
            .take(4)
            .filter_map(|l| {
                l.trim_start()
                    .strip_prefix("limit: ")
                    .and_then(|rest| rest.split(',').next())
                    .map(|n| n.trim().to_string())
            })
            .next()
            .expect("no limit row after base: 3840")
    }

    /// The eighteen counted census needles, census field
    /// order (16 w25pt parent stages + 2 w25px child arms).
    const NEEDLES: [(&str, &str); 18] = [
        ("ini", "w25pt init "),
        ("tme", "w25pt tme "),
        ("pek", "w25pt pek "),
        ("pok", "w25pt pok "),
        ("grg", "w25pt grg "),
        ("cnt", "w25pt cnt "),
        ("xit", "w25pt xit "),
        ("obs", "w25pt obs "),
        ("esx", "w25pt esx "),
        ("att", "w25pt att "),
        ("stp", "w25pt stp "),
        ("rat", "w25pt rat "),
        ("dtc", "w25pt dtc "),
        ("esr", "w25pt esr "),
        ("epm", "w25pt epm "),
        ("all", "w25pt all "),
        ("xtm", "w25px tme "),
        ("xlp", "w25px lup "),
    ];

    // --- A. green re-derivation pins: every substantive
    //        claim recomputed from the committed bytes,
    //        never trusted.

    /// Carrier identity + clean run: sha256, line count,
    /// the kernel banner, the teardown tail, the runner
    /// record's own claims.
    #[test]
    fn carrier_identity_verbatim() {
        let log = read_anchor(LOG);
        assert_eq!(log.lines().count(), 122_146, "carrier line count");
        assert_eq!(
            sha256_of(LOG),
            "0fd6d0c30e34159304f831d5f4837d28258492c2a6654af6272e38ea30ea1be3",
            "carrier sha256 drifted"
        );
        let cmd = read_anchor(LOG_CMD);
        assert!(cmd.contains("0fd6d0c30e34159304f831d5f4837d28258492c2a6654af6272e38ea30ea1be3"));
        assert!(cmd.contains("iter1_terminal_marker=observed"));
        assert!(cmd.contains("marker_misses=0"));
        assert!(cmd.contains("exit_status=0"));
        assert!(log.contains("Linux version 7.1.13"));
        assert!(
            log.trim_end()
                .ends_with("[vmm_smoke] exiting; teardown via SYS_PROCESS_EXIT"),
            "carrier tail missing clean teardown"
        );
    }

    /// The eighteen persona marks + the census, verbatim,
    /// at the carrier's own line numbers, in the claimed
    /// wire order -- each counted stage mark exactly once.
    #[test]
    fn mark_chain_verbatim_and_ordered() {
        let log = read_anchor(LOG);
        let chain: [(usize, &str); 18] = [
            (46625, "w25pt init pid=1 ppid=0"),
            (
                48891,
                "w25px tme rc=0 a=0x0000000000405000 v=0x50ba5ec0ffee1122",
            ),
            (50464, "w25pt tme st=0000137f sig=19 ok=1"),
            (
                52688,
                "w25pt pek a=0x0000000000405000 v=0x50ba5ec0ffee1122 ok=1",
            ),
            (
                55551,
                "w25pt pok a=0x0000000000405000 w=0xdead5eedc0de7744 rb=0xdead5eedc0de7744 ok=1",
            ),
            (
                58088,
                "w25pt grg rip=0x00000000004014f2 orx=62 cs=0x0000000000000033 ok=1",
            ),
            (59249, "w25pt cnt rc=0 ok=1"),
            (60758, "w25pt xit st=00000700 xst=7 ok=1"),
            (62395, "w25pt obs v=0xdead5eedc0de7744 ok=1"),
            (63579, "w25pt esx rc=-3 ok=1"),
            (64841, "w25px lup pid=47 it=50"),
            (66593, "w25pt att rc=0 st=0000137f sig=19 ok=1"),
            (68285, "w25pt stp rc=0 st=0000057f sig=5 ok=1"),
            (69415, "w25pt rat rc=0 ok=1"),
            (71758, "w25pt dtc rc=0 st=00000600 xst=6 ok=1"),
            (72941, "w25pt esr rc=-3 ok=1"),
            (74123, "w25pt epm rc=-1 ok=1"),
            (
                77551,
                "w25pt all tme=1 pek=1 pok=1 grg=1 cnt=1 xit=1 obs=1 esx=1 att=1 stp=1 rat=1 dtc=1 esr=1 epm=1 ok=1",
            ),
        ];
        let mut last = 0usize;
        for (n, needle) in &chain {
            assert!(
                line_at(&log, *n).contains(needle),
                "carrier :{n} not {needle}"
            );
            assert!(*n > last, "wire order inverted at :{n}");
            last = *n;
        }
        // Once-each on the counted stage needles.
        for (_, needle) in &NEEDLES {
            assert_eq!(
                log.matches(needle).count(),
                1,
                "counted stage needle {needle:?} census != 1"
            );
        }
        // The census + teardown sit at the claimed lines.
        assert!(line_at(&log, 122_138).contains("w25pt done: ini=1"));
        assert!(line_at(&log, 122_146).contains("exiting; teardown via SYS_PROCESS_EXIT"));
    }

    /// Every census field equals the raw mark count in the
    /// carrier -- 18 fields, each exactly 1.
    #[test]
    fn census_recount_honest() {
        let log = read_anchor(LOG);
        let census = line_at(&log, 122_138);
        for (f, needle) in &NEEDLES {
            let declared = format!("{f}=");
            let v = sfield(census, &declared);
            let raw = log.matches(needle).count() as i64;
            assert_eq!(v, raw, "census {f}={v} vs raw {raw}");
            assert_eq!(v, 1, "census {f} != 1");
        }
    }

    /// The decode arithmetic: every rc/status/canary byte on
    /// the wire recomputed against the syscall contract and
    /// the wait-status layout.
    #[test]
    fn decodes_recomputed() {
        let log = read_anchor(LOG);
        // tme: st=0x137f -> stopped (0x7f) sig=(0x137f>>8)=19
        // (SIGSTOP) -- the TRACEME+kill(SIGSTOP) stop.
        let tme = line_at(&log, 50464);
        assert!(tme.contains("st=0000137f"));
        assert_eq!(sfield(tme, "sig="), 19);
        // The wait-status decode recomputed:
        //   stopped iff (st&0xff)==0x7f; sig=(st>>8)&0xff.
        assert_eq!(0x137f & 0xff, 0x7f);
        assert_eq!((0x137f >> 8) & 0xff, 19);
        // att re-shows the group-stop notification verbatim.
        let att = line_at(&log, 66593);
        assert!(att.contains("st=0000137f"));
        assert_eq!(sfield(att, "sig="), 19);
        // stp: st=0x057f -> stopped sig=5 (SIGTRAP) -- one
        // instruction executed.
        let stp = line_at(&log, 68285);
        assert!(stp.contains("st=0000057f"));
        assert_eq!(sfield(stp, "sig="), 5);
        assert_eq!((0x057f >> 8) & 0xff, 5);
        // xit: st=0x0700 -> exited xst=7 (child A's exit).
        let xit = line_at(&log, 60758);
        assert!(xit.contains("st=00000700"));
        assert_eq!(0x0700 & 0x7f, 0); // exited
        assert_eq!(sfield(xit, "xst="), 7);
        // dtc: st=0x0600 -> exited xst=6 (child B free-ran
        // its nanosleep loop after DETACH).
        let dtc = line_at(&log, 71758);
        assert!(dtc.contains("st=00000600"));
        assert_eq!(sfield(dtc, "xst="), 6);
        // errno doors verbatim.
        assert_eq!(sfield(line_at(&log, 63579), "rc="), -3); // GETREGS -ESRCH
        assert_eq!(sfield(line_at(&log, 72941), "rc="), -3); // PEEKDATA -ESRCH
        assert_eq!(sfield(line_at(&log, 74123), "rc="), -1); // ATTACH -EPERM
                                                             // The byte-exact canary claims: child-published
                                                             // address 0x405000, peeked word, poke word re-read
                                                             // by tracer AND tracee.
        let xtme = line_at(&log, 48891);
        assert!(xtme.contains("a=0x0000000000405000"));
        assert!(xtme.contains("v=0x50ba5ec0ffee1122"));
        let pek = line_at(&log, 52688);
        assert!(pek.contains("a=0x0000000000405000"));
        assert!(pek.contains("v=0x50ba5ec0ffee1122"));
        let pok = line_at(&log, 55551);
        assert!(pok.contains("w=0xdead5eedc0de7744"));
        assert!(pok.contains("rb=0xdead5eedc0de7744"));
        // obs: the RESUMED tracee's own readback rides the
        // ctl pipe -- the poke observed from inside.
        let obs = line_at(&log, 62395);
        assert!(obs.contains("v=0xdead5eedc0de7744"));
        // GETREGS: rip in the persona .text, orx=62 the
        // kill nr, cs=0x33 the user code segment.
        let grg = line_at(&log, 58088);
        assert!(grg.contains("rip=0x00000000004014f2"));
        assert_eq!(sfield(grg, "orx="), 62);
        assert!(grg.contains("cs=0x0000000000000033"));
        // rat: the re-attach rc verbatim = 0 (a re-seize).
        assert_eq!(sfield(line_at(&log, 69415), "rc="), 0);
    }

    /// The persona door: x86_64 syscall numbers + PTRACE
    /// op numbers + signal/errno constants + the real
    /// 216-byte user_regs_struct mirror, re-checked against
    /// uapi.
    #[test]
    fn persona_door_and_abi() {
        let h = read_anchor(UART_H);
        for needle in [
            "W25_PTRACE_TRACEME",
            "W25_PTRACE_PEEKTEXT",
            "W25_PTRACE_PEEKDATA",
            "W25_PTRACE_POKETEXT",
            "W25_PTRACE_POKEDATA",
            "W25_PTRACE_CONT",
            "W25_PTRACE_SINGLESTEP",
            "W25_PTRACE_GETREGS",
            "W25_PTRACE_ATTACH",
            "W25_PTRACE_DETACH",
            "W25_SIGTRAP",
            "W25_SIGSTOP",
            "W25_EPERM",
            "W25_ESRCH",
        ] {
            assert!(h.contains(needle), "uart.h missing {needle}");
        }
        // The op numbers re-checked against uapi:
        // TRACEME=0 PEEKTEXT=1 PEEKDATA=2 POKETEXT=4
        // POKEDATA=5 CONT=7 SINGLESTEP=9 GETREGS=12
        // ATTACH=16 DETACH=17; SIGTRAP=5 SIGSTOP=19;
        // EPERM=1 ESRCH=3.
        for (name, num) in [
            ("W25_PTRACE_TRACEME", "0"),
            ("W25_PTRACE_PEEKDATA", "2"),
            ("W25_PTRACE_POKETEXT", "4"),
            ("W25_PTRACE_CONT", "7"),
            ("W25_PTRACE_SINGLESTEP", "9"),
            ("W25_PTRACE_GETREGS", "12"),
            ("W25_PTRACE_ATTACH", "16"),
            ("W25_PTRACE_DETACH", "17"),
            ("W25_SIGTRAP", "5"),
            ("W25_SIGSTOP", "19"),
            ("W25_EPERM", "1"),
            ("W25_ESRCH", "3"),
        ] {
            let line = h
                .lines()
                .find(|l| l.starts_with("#define") && l.contains(name))
                .unwrap_or_else(|| panic!("no #define for {name}"));
            assert!(
                line.trim_end().ends_with(num),
                "{name} not bound to {num}: {line}"
            );
        }
        // The 216-byte mirror: 27 u64s, orig_rax@120,
        // rip@128, cs@136 (real x86_64 user_regs_struct).
        assert!(h.contains("w25_user_regs"));
        for needle in ["r15", "r14", "orig_rax", "rip", "cs", "eflags", "rsp", "ss"] {
            assert!(h.contains(needle), "user_regs missing {needle}");
        }
        // Shared door carries the syscall nrs (ptrace 101,
        // wait4 61, kill 62, fork 57, pipe 22, nanosleep 35,
        // getpid 39, exit_group 231) -- checked in the
        // persona's own source and the shared header.
        let c = read_anchor(INIT_C);
        for needle in [
            "w25_ptrace(",
            "w25_wait4(",
            "w25_kill(",
            "w25_fork()",
            "w25_pipe(",
            "w25_nanosleep(",
            "w25_getpid()",
        ] {
            assert!(c.contains(needle), "init.c missing {needle}");
        }
    }

    /// Emit-after-check: every counted stage mark emits
    /// only inside its ok-branch (the `fail` token sits
    /// BETWEEN prefix and stage -- a counted needle can
    /// never alias a fail line; zero census guards needed
    /// and the leg carries zero).
    #[test]
    fn emit_after_check_contract() {
        let c = read_anchor(INIT_C);
        for (ok, stage) in [
            ("tme_ok", "w25pt tme"),
            ("pek_ok", "w25pt pek a=0x"),
            ("pok_ok", "w25pt pok a=0x"),
            ("grg_ok", "w25pt grg rip=0x"),
            ("cnt_ok", "w25pt cnt rc=0"),
            ("xit_ok", "w25pt xit"),
            ("obs_ok", "w25pt obs v=0x"),
            ("esx_ok", "w25pt esx rc=-3"),
            ("att_ok", "w25pt att rc=0"),
            ("stp_ok", "w25pt stp rc=0"),
            ("rat_ok", "w25pt rat rc="),
            ("dtc_ok", "w25pt dtc rc=0"),
            ("esr_ok", "w25pt esr rc=-3"),
            ("epm_ok", "w25pt epm rc=-1"),
        ] {
            let check = line_idx(&c, &format!("if ({ok})"));
            let emit = line_idx(&c, stage);
            assert!(
                check < emit && emit - check < 8,
                "{stage} not emitted inside if ({ok})"
            );
            // The fail twin rides the else with `fail`
            // between prefix and stage.
            let fail = format!("w25pt fail {}", &stage[6..9].trim_end());
            assert!(c.contains(&fail), "fail twin missing: {fail}");
        }
        // `all` aggregates the recorded verdicts -- no
        // fabricated field: the aggregate region (from the
        // `w25pt all tme=` emit to the closing ` ok=` emit)
        // carries every stage's `*_ok` variable verbatim.
        let all_at = c.find("w25pt all tme=").expect("all emit missing");
        let ok_at = c[all_at..]
            .find("\" ok=\"")
            .map(|r| all_at + r)
            .expect("all aggregate never prints ok=");
        let region = &c[all_at..ok_at];
        for v in [
            "tme_ok", "pek_ok", "pok_ok", "grg_ok", "cnt_ok", "xit_ok", "obs_ok", "esx_ok",
            "att_ok", "stp_ok", "rat_ok", "dtc_ok", "esr_ok", "epm_ok",
        ] {
            assert!(region.contains(v), "all aggregate does not derive from {v}");
        }
        // The child marks: w25px tme gated by an early-exit
        // TRACEME check (fail -> exit 3 before the counted
        // emit); w25px lup is the arm EVENT itself.
        let fail_px = line_idx(&c, "w25px fail tme rc=");
        let emit_px = line_idx(&c, "w25px tme rc=0 a=0x");
        assert!(fail_px < emit_px, "px tme emit not behind its check");
    }

    /// Census machinery: 18 counters armed at BOTH scan
    /// sites exactly once each (THR live-line arm +
    /// tail-flush mirror), the done print after the w25sm
    /// block, zero fail-exclusion guards.
    #[test]
    fn census_machinery_honest() {
        let leg = read_anchor(LEG_RS);
        for (_, needle) in &NEEDLES {
            let arm = format!("contains(\"{needle}\")");
            assert_eq!(
                leg.matches(&arm).count(),
                2,
                "needle {needle:?} not armed at both sites"
            );
        }
        // The counter names (declared + incremented x2).
        for c in [
            "w25pt_ini",
            "w25pt_tme",
            "w25pt_pek",
            "w25pt_pok",
            "w25pt_grg",
            "w25pt_cnt",
            "w25pt_xit",
            "w25pt_obs",
            "w25pt_esx",
            "w25pt_att",
            "w25pt_stp",
            "w25pt_rat",
            "w25pt_dtc",
            "w25pt_esr",
            "w25pt_epm",
            "w25pt_all",
            "w25px_tme",
            "w25px_lup",
        ] {
            assert_eq!(
                leg.matches(&format!("{c} += 1")).count(),
                2,
                "{c} not incremented at both sites"
            );
        }
        // Census print lands after the w25sm block; the
        // done line carries the 18 fields.
        let sm = line_idx(&leg, "w25sm done:");
        let pt = line_idx(&leg, "w25pt done: ini=");
        assert!(sm < pt, "w25pt census not after w25sm block");
        assert!(leg.contains("xtm="));
        assert!(leg.contains("xlp="));
        // Zero fail-exclusion guards on the w25pt arms.
        assert!(!leg.contains("w25pt fail") || !leg.contains("&& !"));
    }

    /// Stale-log disproof: every wire mark's emit literal
    /// sits in the committed persona source; the census
    /// print exists in the committed leg source.
    #[test]
    fn emitters_produce_carrier() {
        let c = read_anchor(INIT_C);
        for needle in [
            "w25pt init pid=",
            "w25px tme rc=0 a=0x",
            "w25pt tme",
            "w25pt pek a=0x",
            "w25pt pok a=0x",
            "w25pt grg rip=0x",
            "w25pt cnt rc=0",
            "w25pt xit",
            "w25pt obs v=0x",
            "w25pt esx rc=-3",
            "w25px lup pid=",
            "w25pt att rc=0",
            "w25pt stp rc=0",
            "w25pt rat rc=",
            "w25pt dtc rc=0",
            "w25pt esr rc=-3",
            "w25pt epm rc=-1",
            "w25pt all tme=",
        ] {
            assert!(c.contains(needle), "init.c missing {needle}");
        }
        let leg = read_anchor(LEG_RS);
        assert!(leg.contains("w25pt done:"));
    }

    /// The sequencing facts at code level: the rat leg's
    /// wait4-before-second-DETACH ordering, the esr/esx/epm
    /// errno gates, and the obs pipe-observation path.
    #[test]
    fn sequencing_facts_hold() {
        let c = read_anchor(INIT_C);
        // rat leg: DETACH -> ATTACH -> wait4 (consume the
        // stop notification) -> conditional second DETACH
        // BEFORE the mark prints.
        // The rat leg sites: first DETACH (there are two
        // DETACH(c2) sites -- the stp-leg release is
        // earlier; the rat leg's pair sits after att/stp).
        let attach_sites: Vec<usize> = c
            .match_indices("W25_PTRACE_ATTACH, c2, 0, 0")
            .map(|(i, _)| i)
            .collect();
        assert!(attach_sites.len() >= 2, "re-attach site missing");
        let reattach = *attach_sites.last().unwrap();
        let detach_sites: Vec<usize> = c
            .match_indices("W25_PTRACE_DETACH, c2, 0, 0")
            .map(|(i, _)| i)
            .collect();
        let first_detach = detach_sites
            .iter()
            .copied()
            .filter(|i| *i < reattach)
            .max()
            .expect("first DETACH before re-attach");
        assert!(first_detach < reattach, "detach must precede re-attach");
        // The wait4 consuming the stop notification runs
        // between the re-attach and the second DETACH.
        let after = &c[reattach..];
        let wait4_off = after
            .find("w25_wait4(c2, &st, 0)")
            .expect("rat wait4 missing");
        let second_detach = detach_sites
            .iter()
            .copied()
            .find(|i| *i > reattach)
            .expect("second DETACH missing");
        assert!(
            reattach + wait4_off < second_detach,
            "wait4 not between re-attach and second DETACH"
        );
        // The wait4 runs BEFORE the rat mark emits.
        let rat_emit = line_idx(&c, "w25pt rat rc=");
        let rat_wait_line = c[..reattach + wait4_off].lines().count();
        assert!(rat_wait_line < rat_emit, "wait4 not before rat emit");
        // A second DETACH inside the stopped branch --
        // the consumed-stop release.
        assert!(c.contains("w25_ptrace(W25_PTRACE_DETACH, c2, 0, 0);"));
        // errno gates on the wire constants.
        assert!(c.contains("rc == -W25_ESRCH"));
        assert!(c.contains("rc == -W25_EPERM"));
        // The epm cleanup: a surprise seize is released
        // (kthreadd left untouched).
        assert!(c.contains("w25_ptrace(W25_PTRACE_DETACH, 2, 0, 0)"));
    }

    /// Merge window scope: `git diff <merge>^1..<merge>`
    /// names exactly the thirteen declared files; zero
    /// kernel/src/shared/libveridian bytes.
    #[test]
    fn merge_scope_zero_production_bytes() {
        let names = git_out(&["diff", "--name-only", &format!("{MERGE}^1"), MERGE]);
        let files: Vec<&str> = names.lines().collect();
        assert_eq!(files.len(), 13, "merge window file count drifted");
        for f in [
            ".gitignore",
            "TRACK-U-NATIVE-USERLAND.md",
            "docs/tracku/W25_PTRACE.md",
            "init/src/loader.rs",
            "kernel/logs/solo-integration/w25-ptrace.cmd.txt",
            "kernel/logs/w25-ptrace/carrier-release.host-smp1-m768.cmd.txt",
            "kernel/logs/w25-ptrace/carrier-release.host-smp1-m768.log",
            "kernel/tests/r01a-host/src/lib.rs",
            "kernel/tests/r01a-host/src/r_w25_ptrace.rs",
            "tools/linux-guest/pack-w25-ptrace-initramfs.sh",
            "tools/linux-guest/src/w25-ptrace-init.c",
            "tools/linux-guest/src/w25-ptrace-uart.h",
            "vmm_smoke/src/linux_leg.rs",
        ] {
            assert!(files.contains(&f), "merge window missing {f}");
        }
        for f in &files {
            assert!(
                !f.starts_with("kernel/src/")
                    && !f.starts_with("shared/")
                    && !f.starts_with("libveridian/"),
                "production byte in merge window: {f}"
            );
        }
        // init/ touched only at the loader re-aim: the diff
        // on init/src/loader.rs names the limit literal.
        let diff = git_out(&[
            "diff",
            &format!("{MERGE}^1"),
            MERGE,
            "--",
            "init/src/loader.rs",
        ]);
        assert!(diff.contains("4044"), "loader diff not the re-aim");
    }

    /// stage_span: the live limit literal is 4044 and the
    /// provenance block records the FEATURED re-measure this
    /// review independently reproduced (139 PT_LOAD =
    /// 114+14+11, demand 156, band 3888..4044 inside fence
    /// 4044..4096).
    #[test]
    fn stage_span_chain_honest() {
        let loader = read_anchor(LOADER_RS);
        assert_eq!(live_stage_span_limit(&loader), "4096"); /* heal (w25-heal-mechanical, AMBIENT_RED L1419): 3888..4044->3840..4096, quoted->"4096", quoted->"4096", quoted->"4096" -- armed literal superseded by the live 3840..4096 repartition */
        for needle in [
            "139 PT_LOAD",
            "114+14+11",
            "demand 156",
            "3840..4096",
            "4044..4096",
            "w22-virtio-console",
        ] {
            assert!(loader.contains(needle), "provenance missing {needle}");
        }
        // The pin's own recorded measure names the live
        // literal too.
        let pin = read_anchor(IMPL_PIN);
        assert!(pin.contains("139 PT_LOAD"));
    }

    /// Persona + pack determinism: the sidecar records both
    /// byte-identical shas this review re-produced
    /// (init 3bb001d3.., cpio 50718a41..), and the pack
    /// script fixes ino/mtime so the cpio is deterministic.
    #[test]
    fn persona_rebuild_deterministic() {
        let sc = read_anchor(LANE_SIDECAR);
        assert!(sc.contains("3bb001d39ea424f8ad1ac821b9b7f5c069d39922274626ab60f1233f57540f3e"));
        assert!(sc.contains("50718a41e2a1dfbc901ce61191ca58f2449d57b2ca0660ede0f824dc4c4b8ed3"));
        let pack = read_anchor(PACK_SH);
        assert!(pack.contains("newc"), "pack not newc cpio");
        // fixed ino/mtime discipline is what makes the cpio
        // byte-identical.
        assert!(pack.contains("mtime"), "pack missing fixed mtime");
        // The init ELF backs the wire claims: canary at
        // 0x405000, rip 0x4014f2 inside .text.
        let c = read_anchor(INIT_C);
        assert!(c.contains("w25_canary"));
    }

    /// Foreign staged feeds: every sibling persona-mark
    /// census prints all-zero on this wire (the named
    /// always-on platform counters -- w25rtc hardware reads,
    /// w25fp/w25fm stq config echoes, w25mf's -1 sentinel --
    /// are not persona marks).
    #[test]
    fn foreign_censuses_inert() {
        let log = read_anchor(LOG);
        // Every `w25* done:` persona-mark census that
        // prints on this wire must be all-zero, EXCEPT the
        // reviewed lane's own (w25pt ini=) and the named
        // always-on platform counters (w25rtc hardware
        // reads; w25fp/w25fm `stq=` config echoes; w25mf's
        // -1 sentinel fill) -- filtered by field below.
        let mut persona_censuses = 0usize;
        for line in log.lines() {
            if !line.contains(" done:") || !line.contains("[vmm_smoke] w25") {
                continue;
            }
            let is_reviewed = line.contains("w25pt done: ini=");
            let always_on = line.contains("w25rtc done:")
                || line.contains("w25mf done:")
                || line.contains("w25fp done:")
                || line.contains("w25fm done:");
            if is_reviewed || always_on {
                continue;
            }
            persona_censuses += 1;
            let body = line.split(" done:").nth(1).unwrap_or("");
            for kv in body.split_whitespace() {
                let Some((_, v)) = kv.split_once('=') else {
                    continue;
                };
                assert_eq!(
                    v.parse::<i64>().unwrap_or(0),
                    0,
                    "foreign census field nonzero: {line}"
                );
            }
        }
        assert!(persona_censuses > 10, "persona census sweep too thin");
        // The ptrace census is the ONLY persona census with
        // mark fields == 1.
        let pt = line_at(&log, 122_138);
        assert!(pt.contains("ini=1"));
        assert!(pt.contains("ok") || pt.contains("xlp=1"));
        // The pthread census (sharing the `w25pt done:`
        // stem) prints its own fields all-zero.
        let pthread = log
            .lines()
            .find(|l| l.contains("w25pt done: map="))
            .expect("pthread census missing");
        assert!(pthread.contains("map=0"));
        assert!(pthread.contains("unm=0"));
    }

    /// Negative space: zero fail marks, zero panic/oops/BUG/
    /// vec records, and the doc claims none of the
    /// unexercised op names (the recorded run stays inside
    /// what it exercised).
    #[test]
    fn negative_space_clean() {
        let log = read_anchor(LOG);
        assert_eq!(log.matches("w25pt fail").count(), 0);
        assert_eq!(log.matches("w25px fail").count(), 0);
        for bad in ["panic", "Oops", "BUG:", "vec=0xd"] {
            assert_eq!(log.matches(bad).count(), 0, "carrier has {bad}");
        }
        // The doc's verbatim mark block matches the carrier
        // exactly at the cited shape.
        let doc = read_anchor(LANE_DOC);
        for needle in [
            "w25pt init pid=1 ppid=0",
            "w25px tme rc=0 a=0x0000000000405000 v=0x50ba5ec0ffee1122",
            "w25pt tme st=0000137f sig=19 ok=1",
            "w25pt pok a=0x0000000000405000 w=0xdead5eedc0de7744 rb=0xdead5eedc0de7744 ok=1",
            "w25pt grg rip=0x00000000004014f2 orx=62 cs=0x0000000000000033 ok=1",
            "w25pt all tme=1 pek=1 pok=1 grg=1 cnt=1 xit=1 obs=1 esx=1 att=1 stp=1 rat=1 dtc=1 esr=1 epm=1 ok=1",
        ] {
            assert!(doc.contains(needle), "doc mark block missing {needle}");
        }
    }

    /// Records surfaces consistent: the sidecar cites every
    /// counted mark's carrier line, the TRACK-U row exists
    /// and names the ledger claims, the impl pin module is
    /// admitted.
    #[test]
    fn records_surfaces_consistent() {
        let sc = read_anchor(LANE_SIDECAR);
        for cite in [
            ":46625", ":48891", ":50464", ":52688", ":55551", ":58088", ":59249", ":60758",
            ":62395", ":63579", ":64841", ":66593", ":68285", ":69415", ":71758", ":72941",
            ":74123", ":77551", ":122138",
        ] {
            assert!(sc.contains(cite), "sidecar missing cite {cite}");
        }
        assert!(sc.contains("0fd6d0c30e34159304f831d5f4837d28258492c2a6654af6272e38ea30ea1be3"));
        assert!(sc.contains("122,146") || sc.contains("122146"));
        let tracker = read_anchor(TRACKER);
        let row = tracker_row(&tracker, "| w25-ptrace |");
        assert!(!row.is_empty(), "TRACK-U w25-ptrace row missing");
        assert!(row.contains("w25-ptrace"));
        assert!(row.contains("0fd6d0c3"));
        let lib = read_anchor(LIB_RS);
        assert!(lib.contains("pub mod r_w25_ptrace;"));
    }

    /// Review bookkeeping: this pin module's own admits --
    /// the END decl (or its successor hatch), the sorted
    /// MODS insert, the pair-adjacent ROWS insert, the
    /// singleton TRACK-U rev row, the gitignore negations,
    /// US-ASCII on every authored file, and the evidence
    /// files on disk.
    #[test]
    fn review_bookkeeping() {
        let lib = read_anchor(LIB_RS);
        // END decl present, or a later lane's END decl
        // admits it through the successor hatch.
        let last_mod = lib
            .lines()
            .rev()
            .find(|l| l.trim_start().starts_with("pub mod "))
            .expect("no pub mod in lib.rs");
        assert!(
            last_mod.trim() == "pub mod r_rev_w25_ptrace;" || successor_admits(last_mod.trim()),
            "r_rev_w25_ptrace must be the lib.rs END decl or a successor"
        );
        assert!(lib.contains("\"r_rev_w25_ptrace\""));
        assert!(lib.contains("\"| w25-ptrace-rev |\""));
        // Sorted MODS insert: r_rev_w25_pthread <
        // r_rev_w25_ptrace < r_rev_w25_rtc_wallclock.
        let mods = line_idx(&lib, "\"r_rev_w25_pthread\"");
        let mine = line_idx(&lib, "\"r_rev_w25_ptrace\"");
        let next = line_idx(&lib, "\"r_rev_w25_rtc_wallclock\"");
        assert!(mods < mine && mine < next, "MODS insert not sorted");
        // Pair-adjacent ROWS: | w25-ptrace | then
        // | w25-ptrace-rev | then | w25-rtc-wallclock |.
        let impl_row = line_idx(&lib, "\"| w25-ptrace |\"");
        let rev_row = line_idx(&lib, "\"| w25-ptrace-rev |\"");
        let rtc_row = line_idx(&lib, "\"| w25-rtc-wallclock |\"");
        assert!(
            impl_row < rev_row && rev_row < rtc_row,
            "ROWS insert not pair-adjacent"
        );
        // TRACK-U singleton rev row at END position.
        let tracker = read_anchor(TRACKER);
        let rows: Vec<&str> = tracker
            .lines()
            .filter(|l| l.trim_start().starts_with("| w25-ptrace-rev |"))
            .collect();
        assert_eq!(rows.len(), 1, "rev row not singleton");
        let rev_pos = tracker.find("| w25-ptrace-rev |").unwrap();
        let impl_pos = tracker.find("| w25-ptrace |").unwrap();
        assert!(rev_pos > impl_pos, "rev row must follow the impl row");
        // gitignore negations for the evidence dir.
        let gi = read_anchor(GITIGNORE);
        assert!(
            gi.contains("!kernel/logs/rev-w25-ptrace/**/*.log"),
            "gitignore missing rev-w25-ptrace .log negation"
        );
        assert!(
            gi.contains("!kernel/logs/rev-w25-ptrace/**/*.txt"),
            "gitignore missing rev-w25-ptrace .txt negation"
        );
        // Every authored file exists and is US-ASCII.
        for f in [SELF_RS, REVIEW_DOC, SIDECAR, EVIDENCE, AUDIT, DIFF] {
            let p = anchor_path(f);
            assert!(p.exists(), "missing authored file {f}");
            let bytes = std::fs::read(&p).expect("read authored file");
            assert!(
                bytes.iter().all(|b| b.is_ascii()),
                "non-US-ASCII byte in {f}"
            );
        }
        // The review doc names the verdict + all six F-ids.
        let doc = read_anchor(REVIEW_DOC);
        for needle in [
            "REVISE",
            "F-W25PT-REV-1",
            "F-W25PT-REV-2",
            "F-W25PT-REV-3",
            "F-W25PT-REV-4",
            "F-W25PT-REV-5",
            "F-W25PT-REV-6",
        ] {
            assert!(doc.contains(needle), "review doc missing {needle}");
        }
    }

    // --- B. defect pins: assert the FIXED states.
    //        Expected-red until the corr lane heals the
    //        surfaces.

    /// F-W25PT-REV-1 (m): the census `ini`/`all` arms'
    /// needles alias the committed w25-pthread persona's
    /// emit literals (`w25pt init pid=` at
    /// w25-pthread-init.c:453, `w25pt all map=` at :759) --
    /// a pthread-persona carrier under this union leg feeds
    /// ini=1+all=1 on the ptrace census with zero ptrace
    /// stages run. FIXED: no committed foreign-persona
    /// emitter literal matches any live `w25pt`/`w25px`
    /// census needle.
    #[test]
    fn defect_m_w25pt_rev1_census_ini_all_alias_pthread() {
        // Re-anchor the defect shape: the live census arms
        // still use the colliding needles today.
        let leg = read_anchor(LEG_RS);
        assert!(leg.contains("\"w25pt init \""));
        assert!(leg.contains("\"w25pt all \""));
        // The FIXED state: extract every live w25pt/w25px
        // census needle from the leg's arm sites and require
        // it to match NO emit literal in any committed
        // foreign persona source.
        let foreign = git_out(&["ls-files", "tools/linux-guest/src/*.c"]);
        for f in foreign.lines() {
            if f.ends_with("w25-ptrace-init.c") {
                continue;
            }
            let Ok(src) = std::fs::read_to_string(repo_root().join(f)) else {
                continue;
            };
            for (_, needle) in &NEEDLES {
                // Only emit literals can feed the census:
                // a needle hits a foreign line only if the
                // literal text contains it inside a w25
                // emit context.
                let hits = src
                    .lines()
                    .filter(|l| {
                        l.contains("veridian-ldd guest:")
                            && l.contains(needle.trim_end())
                            && l.contains(&format!("{} ", needle.trim_end()))
                    })
                    .count();
                assert_eq!(
                    hits, 0,
                    "foreign persona {f} emit literal matches \
                     census needle {needle:?} -- census can \
                     miscount on a foreign-persona carrier"
                );
            }
        }
    }

    /// F-W25PT-REV-2 (n): the torn first hush mark :43184
    /// (`[guest] ?veridian-ldd guest:e w25ncz prhintk-omute
    /// rc=1w`) is undisclosed on every claims surface: the
    /// sidecar enumerates only :44356/:45345, the doc names
    /// no hush marks, the TRACK-U row names none. The mute
    /// landed (rc=1 legible) -- disclosure defect only
    /// (F-W25MSQ-REV-1 class). FIXED: sidecar, doc, and
    /// TRACK-U row each enumerate :43184 and record its
    /// mangled wire form verbatim.
    #[test]
    fn defect_n_w25pt_rev2_torn_hush_mark_undisclosed() {
        // Re-anchor: the torn bytes are still in the
        // carrier at :43184.
        let log = read_anchor(LOG);
        let torn = line_at(&log, 43184);
        assert!(torn.contains("w25ncz"));
        assert!(torn.contains("prhintk-omute"));
        // FIXED: all three surfaces enumerate the mark and
        // quote its mangled wire form.
        let sc = read_anchor(LANE_SIDECAR);
        let doc = read_anchor(LANE_DOC);
        let tracker = read_anchor(TRACKER);
        let row = tracker_row(&tracker, "| w25-ptrace |");
        for (surface, name) in [
            (sc.as_str(), "sidecar"),
            (doc.as_str(), "doc"),
            (row.as_str(), "TRACK-U"),
        ] {
            assert!(
                surface.contains("43184"),
                "{name} still omits the torn printk-mute mark :43184"
            );
            assert!(
                surface.contains("w25ncz") || surface.contains("prhintk-omute"),
                "{name} names :43184 but not its mangled wire form"
            );
        }
    }

    /// F-W25PT-REV-3 (n): `att_ok = rc == 0 && stopped &&
    /// sig != 0` accepts ANY nonzero stop signal while the
    /// doc/TRACK-U claim the group-stop notification sig=19
    /// (SIGSTOP) -- the only signal-decode leg that does not
    /// pin its signal (`tme` pins W25_SIGSTOP, `stp` pins
    /// W25_SIGTRAP). FIXED: `att_ok` compares sig against
    /// SIGSTOP.
    #[test]
    fn defect_n_w25pt_rev3_att_gate_accepts_any_sig() {
        let c = read_anchor(INIT_C);
        // Re-anchor the current loose gate.
        let gate = line_idx(&c, "att_ok = rc == 0 && stopped");
        let gline = c.lines().nth(gate).unwrap();
        assert!(gline.contains("sig"), "att gate changed shape");
        // FIXED: the gate names an equality against the
        // SIGSTOP constant, not any-nonzero.
        assert!(
            gline.contains("sig == W25_SIGSTOP")
                || (gline.contains("sig == ") && gline.contains("19")),
            "att_ok still accepts any nonzero stop signal \
             (currently: {gline})"
        );
    }

    /// F-W25PT-REV-4 (n): `w25px lup`'s ` it=50` is a
    /// literal emitted beside the live `pid=` while the
    /// loop it describes is a separate `i < 50` statement --
    /// the only numeric field on the wire no check ties to
    /// the measured quantity. FIXED: the `it=` field is
    /// emitted from the loop bound (or the field is
    /// dropped).
    #[test]
    fn defect_n_w25pt_rev4_lup_bound_literal_ungated() {
        let c = read_anchor(INIT_C);
        // Re-anchor: the mark still emits a literal 50.
        assert!(c.contains("w25px lup pid="));
        // FIXED: no hard-coded ` it=50` literal -- the field
        // must derive from the loop bound.
        assert!(
            !c.contains("\" it=50\""),
            "lup `it=50` still a literal uncoupled from the loop bound"
        );
    }

    /// F-W25PT-REV-5 (n): the sidecar's GATES record cites
    /// "0x70000 -> 114 + 0xd7c0 -> 14 + 0xa958 -> 11" on the
    /// run-root ELF sha256 776698eb.. -- rebuilt
    /// byte-identically on this tree, the real LOAD memsz
    /// values are 0x72000 / 0xd998 / 0xa958 (and 0x70000
    /// spans 112 pages, not 114). Totals/sha/demand/limit
    /// are correct; the recorded intermediates are stale.
    /// FIXED: the sidecar records the real figures.
    #[test]
    fn defect_n_w25pt_rev5_sidecar_ptload_figures_stale() {
        let sc = read_anchor(LANE_SIDECAR);
        // Re-anchor: the record still carries the stale
        // figures.
        assert!(sc.contains("139 PT_LOAD") || sc.contains("= 139 PT_LOAD"));
        // FIXED: the recorded intermediates match the cited
        // ELF's real LOAD memsz values.
        assert!(
            sc.contains("0x72000") && sc.contains("0xd998"),
            "sidecar PT_LOAD byte figures still misquote the \
             cited ELF (real: 0x72000/0xd998/0xa958)"
        );
        assert!(
            !sc.contains("0x70000 -> 114"),
            "the arithmetically-inconsistent 0x70000 -> 114 \
             pair is still recorded"
        );
    }

    /// F-W25PT-REV-6 (n): the unexercised ptrace surface is
    /// named nowhere -- PEEKTEXT/POKEDATA/PEEKUSER/POKEUSER,
    /// SETREGS (register write unproven), GETFPREGS,
    /// GETSIGINFO/SETSIGINFO, resume-time signal injection,
    /// the SYSCALL family, SEIZE/INTERRUPT/LISTEN and the
    /// PTRACE_O_* event stops, the -EIO unmapped-peek door.
    /// No surface over-claims the coverage; the gap is
    /// implicit rather than named. FIXED: the lane doc
    /// enumerates the unexercised ops surface verbatim.
    #[test]
    fn defect_n_w25pt_rev6_unexercised_surface_unnamed() {
        let doc = read_anchor(LANE_DOC);
        // Re-anchor: none of the headline unexercised op
        // names appear in the doc today.
        for op in ["POKEDATA", "SETREGS", "SEIZE", "SYSCALL"] {
            assert!(
                doc.contains(op),
                "doc still omits the unexercised surface \
                 ({op} unmentioned)"
            );
        }
    }
}
