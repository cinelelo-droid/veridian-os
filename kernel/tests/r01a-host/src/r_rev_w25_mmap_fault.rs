//! Lane `rev-w25-mmap-fault`: the hostile independent review
//! of `w25-mmap-fault` (impl merged into `wave1/integration`
//! at `f24404072` -- merge parents `0145bbc33` / `2b52e1879`;
//! integrator heal `35c5a61cc` folded the union stage_span
//! band 4024->4025 (demand 137) + loader arm 5_194->5_206 +
//! the r_audit_merge24/r_audit_merge32 needle re-aims).
//! Verdict: **SOUND** -- 0 critical / 0 major / 0 minor /
//! 2 notes.
//! Review doc `docs/reviews/REVIEW-W25-MMAP-FAULT.md`; evidence
//! `kernel/logs/rev-w25-mmap-fault/`.
//!
//! Green re-derivation pins re-parse the committed carrier
//! verbatim: carrier identity (sha256 `724d561e..fa3c`,
//! 93,443 lines, `iter1_terminal_marker=observed`,
//! `marker_misses=0`, clean SYS_PROCESS_EXIT teardown), the
//! full mark chain + causal order (hush -> init -> ins ->
//! map -> dmd -> ptn -> dlv0 -> adr0 -> dlv1 -> adr1 -> rw2
//! -> unm -> all -> census), byte-exact si_addr re-derivation
//! (exp == got == addr == map+0x101 / map+0x234, and the three
//! `reason=0x0` exception-intercept exits carry the SAME bytes
//! as their exit quals: 0x7fb0c733c000 demand / c101 load /
//! c234 store), the SEGV_ACCERR class check (code=2 on both
//! probes; the probed addresses sit inside the VMA, so ACCERR
//! not MAPERR is the only honest verdict), the real guest #PF
//! path (the exits are vector-14 traps the kernel reflects via
//! `reported_exception` + the guest CR2 shadow restore in
//! vmxrun.rs -- the guest's own fault path, not a VMM
//! short-circuit), the census field-by-field recount, the
//! `all` aggregate's derived-only fields, the census's
//! stub-resistance (park-kill + mark-count granularity), the
//! heal's pure-re-aim delta, the impl pin's sanctioned
//! stage_span supersession, the exact 5-file merge scope, and
//! the honest boundaries (no MAPERR claim, rt_sigreturn
//! defined-but-unexercised, `seg` family naming).
//!
//! Two `defect_*` pins assert the corrected states and stay
//! expected-red until a corr lane heals the impl surfaces:
//!
//! - `defect_n_w25mm_rev1_aborted_leg_overclaim` -- the lane
//!   doc + TRACK-U impl row claim the `<stage> fail`
//!   exclusions mean "an aborted leg can never count as its
//!   stage"; the stage's own `rc`/`ptr` mark emits
//!   unconditionally BEFORE the fail check and still counts --
//!   the exclusion only dedups the separate fail mark, and the
//!   real abort guards are the park-kill plus `all`'s derived
//!   verdicts. FIXED: the wording names the dedup/emit
//!   semantics, not "can never count".
//! - `defect_n_w25mm_rev2_unm_fail_dead_exclusion` -- the
//!   census carries a `unm fail` exclusion for a mark the
//!   persona never emits (`unm` is the only rc stage with no
//!   fail mark -- the w25sg siblings carry per-stage fails);
//!   a failed munmap prints `unm rc=0` verbatim
//!   indistinguishable from success at mark level (the
//!   `rc_unm < 0 ? 0` clamp) and only `all`'s derived field
//!   would show 0. FIXED: the persona emits an `unm fail`
//!   abort mark (family parity) or the mark carries a verdict
//!   field.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;
    use std::process::Command;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_rev_w25_mmap_fault.rs";
    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const VMXRUN_RS: &str = "kernel/src/arch/x86_64/vmxrun.rs";
    const INIT_C: &str = "tools/linux-guest/src/w25-mmap-init.c";
    const UART_H: &str = "tools/linux-guest/src/w25-mmap-uart.h";
    const LOADER_RS: &str = "init/src/loader.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const LANE_DOC: &str = "docs/tracku/W25_MMAP_FAULT.md";
    const LANE_SIDECAR: &str = "kernel/logs/solo-integration/w25-mmap-fault.cmd.txt";
    const IMPL_PIN: &str = "kernel/tests/r01a-host/src/r_w25_mmap_fault.rs";
    const REVIEW_DOC: &str = "docs/reviews/REVIEW-W25-MMAP-FAULT.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/rev-w25-mmap-fault.cmd.txt";
    const GITIGNORE: &str = ".gitignore";
    const LOG: &str = "kernel/logs/w25-mmap-fault/carrier-release.host-smp1-m768.log";
    const LOG_CMD: &str = "kernel/logs/w25-mmap-fault/carrier-release.host-smp1-m768.cmd.txt";

    /// `git diff --name-only <a> <b> -- <paths...>` -> names.
    fn diff_names(from: &str, to: &str, paths: &[&str]) -> Vec<String> {
        let mut args = vec!["diff", "--name-only", from, to, "--"];
        args.extend(paths);
        let out = Command::new("git")
            .args(&args)
            .current_dir(repo_root())
            .output()
            .expect("git diff runs");
        assert!(out.status.success(), "git diff {from}..{to} failed");
        String::from_utf8_lossy(&out.stdout)
            .lines()
            .map(|s| s.to_string())
            .collect()
    }

    /// File contents at a frozen revision -- used for the heal
    /// tip's surfaces so this pin stays green as the union's
    /// loader stage_span keeps advancing past `35c5a61cc`.
    fn git_show(rev: &str, path: &str) -> String {
        let out = Command::new("git")
            .args(["show", &format!("{rev}:{path}")])
            .current_dir(repo_root())
            .output()
            .expect("git show runs");
        assert!(out.status.success(), "git show {rev}:{path} failed");
        String::from_utf8_lossy(&out.stdout).to_string()
    }

    /// 0-based line index of `needle`'s first hit in `src`.
    fn line_idx(src: &str, needle: &str) -> usize {
        src.lines()
            .position(|l| l.contains(needle))
            .unwrap_or_else(|| panic!("needle missing: {needle}"))
    }

    /// Parse `key=<decimal>` from a census/marker line.
    fn field(line: &str, name: &str) -> u64 {
        let at = line.find(name).unwrap_or(0);
        line[at + name.len()..]
            .split(|c: char| c == ',' || c == ' ')
            .find(|s| !s.is_empty())
            .unwrap_or("0")
            .parse()
            .unwrap_or(0)
    }

    /// Decode a `key=<16-hex-digit>` mark field to u64.
    fn hex64(line: &str, name: &str) -> u64 {
        let at = line.find(name).expect("hex field missing");
        let v: String = line[at + name.len()..]
            .chars()
            .take_while(|c| c.is_ascii_hexdigit())
            .collect();
        u64::from_str_radix(&v, 16).expect("hex field parses")
    }

    // --- A. green re-derivation pins: every substantive claim
    //        recomputed from the committed bytes, never trusted.

    /// Carrier identity + clean run: sha256, line count, the
    /// `.cmd.txt` iter/marker claims, kernel banner, teardown.
    #[test]
    fn carrier_identity() {
        let log = read_anchor(LOG);
        assert_eq!(log.lines().count(), 93_443, "carrier line count");
        let out = Command::new("sha256sum")
            .arg(repo_root().join(LOG))
            .output()
            .expect("sha256sum runs");
        let sha = String::from_utf8_lossy(&out.stdout);
        assert!(
            sha.starts_with("724d561edbafd914578406399186a13821def7f01157d7c09ed23d714d08fa3c"),
            "carrier sha256 drifted: {sha}"
        );
        let cmd = read_anchor(LOG_CMD);
        assert!(cmd.contains(
            "iter1_log_sha256=724d561edbafd914578406399186a13821def7f01157d7c09ed23d714d08fa3c"
        ));
        assert!(cmd.contains("iter1_terminal_marker=observed"));
        assert!(cmd.contains("marker_misses=0"));
        assert!(cmd.contains("exit_status=0"));
        assert!(log.contains("Linux version 6.6.14-0-virt"));
        assert!(
            log.trim_end()
                .ends_with("[vmm_smoke] exiting; teardown via SYS_PROCESS_EXIT"),
            "carrier tail missing clean teardown"
        );
    }

    /// The full mark chain verbatim + the causal order: hush ->
    /// init -> ins -> map -> dmd -> ptn -> dlv0 -> adr0 -> dlv1
    /// -> adr1 -> rw2 -> unm -> all -> census. Dedup: exactly
    /// one of each single mark, two each of dlv/adr.
    #[test]
    fn chain_wire_order_verbatim() {
        let log = read_anchor(LOG);
        for needle in [
            "w25mz printk-mute rc=1",
            "w25mz echo-off n/a",
            "w25mz mounts=0",
            "w25mm init pid=1 ppid=0",
            "w25mm ins rc=0",
            "w25mm map ptr=00007fb0c733c000 len=4096 ok=1",
            "w25mm dmd w0=90 r0=90 w1=165 r1=165 ok=1",
            "w25mm ptn rc=0",
            "w25mm dlv sig=11 sno=11 code=2 addr=00007fb0c733c101",
            "w25mm adr n=0 exp=00007fb0c733c101 got=00007fb0c733c101 ok=1",
            "w25mm dlv sig=11 sno=11 code=2 addr=00007fb0c733c234",
            "w25mm adr n=1 exp=00007fb0c733c234 got=00007fb0c733c234 ok=1",
            "w25mm rw2 rc=0 wr=60 rd=60 pv=90 ok=1",
            "w25mm unm rc=0",
            "w25mm all ins=1 map=1 dmd=1 ptn=1 seg=2 adr=2 rw2=1 unm=1 ok=1",
            "w25mm done: ins=1 map=1 dmd=1 ptn=1 dlv=2 adr=2 rw2=1 unm=1",
        ] {
            assert!(log.contains(needle), "carrier missing {needle}");
        }
        // Dedup: singles exactly once, the two probes twice.
        for (needle, want) in [
            ("w25mm init pid=", 1),
            ("w25mm ins rc=", 1),
            ("w25mm map ptr=", 1),
            ("w25mm dmd w0=", 1),
            ("w25mm ptn rc=", 1),
            ("w25mm dlv sig=", 2),
            ("w25mm adr n=", 2),
            ("w25mm rw2 rc=", 1),
            ("w25mm unm rc=", 1),
            ("w25mm all ins=", 1),
            ("w25mm done: ins=", 1),
        ] {
            assert_eq!(log.matches(needle).count(), want, "dedup: {needle} count");
        }
        // No fail marks fired in the clean run.
        for needle in [
            "w25mm ins fail",
            "w25mm map fail",
            "w25mm ptn fail",
            "w25mm rw2 fail",
            "w25mm unm fail",
        ] {
            assert_eq!(log.matches(needle).count(), 0, "{needle} fired");
        }
        // The w25mz hush marks are a separate prefix -- the
        // census needles never collide with them.
        for l in log.lines().filter(|l| l.contains("w25mz")) {
            assert!(!l.contains("w25mm"), "hush line collides: {l}");
        }
        // Causal order on the single wire.
        let order = [
            "w25mm init pid=",
            "w25mm ins rc=",
            "w25mm map ptr=",
            "w25mm dmd w0=",
            "w25mm ptn rc=",
            "addr=00007fb0c733c101",
            "w25mm adr n=0",
            "addr=00007fb0c733c234",
            "w25mm adr n=1",
            "w25mm rw2 rc=",
            "w25mm unm rc=",
            "w25mm all ins=",
            "w25mm done: ins=",
        ];
        let idx: Vec<usize> = order.iter().map(|n| line_idx(&log, n)).collect();
        for w in idx.windows(2) {
            assert!(w[0] < w[1], "order violated: {:?}", order);
        }
    }

    /// si_addr byte-exact, re-derived: the probed addresses are
    /// `map+0x101` / `map+0x234` computed from the carrier's own
    /// map mark; both dlv `addr` fields and both adr `exp`/`got`
    /// fields equal them; and the three exception-intercept
    /// exits carry the same bytes as their exit quals (the raw
    /// CR2 hardware captured at fault time).
    #[test]
    fn si_addr_byte_exact() {
        let log = read_anchor(LOG);
        let map_line = log
            .lines()
            .find(|l| l.contains("w25mm map ptr="))
            .expect("map mark");
        let map = hex64(map_line, "ptr=");
        assert!(map_line.contains(" len=4096"), "map len drift");
        let exp0 = map + 0x101;
        let exp1 = map + 0x234;
        for (i, exp) in [(0, exp0), (1, exp1)] {
            let dlv = log
                .lines()
                .filter(|l| l.contains("w25mm dlv sig="))
                .nth(i)
                .expect("dlv mark");
            let adr = log
                .lines()
                .find(|l| l.contains(&format!("w25mm adr n={i} ")))
                .expect("adr mark");
            assert_eq!(hex64(dlv, "addr="), exp, "dlv{i} addr != exp");
            assert_eq!(hex64(adr, "exp="), exp, "adr{i} exp drift");
            assert_eq!(hex64(adr, "got="), exp, "adr{i} got != si_addr");
            // The VM-exit qualification carries the same bytes.
            let qual_line = format!("qual=0x{exp:x}");
            assert!(log.contains(&qual_line), "no exit qual for {qual_line}");
        }
        // The persona's expectations are runtime-derived from
        // the mmap return, never literals.
        let init = read_anchor(INIT_C);
        assert!(init.contains("exp0 = map + 0x101"));
        assert!(init.contains("exp1 = map + 0x234"));
    }

    /// SEGV_ACCERR is the only honest class: the probed bytes
    /// sit inside the mapped VMA (map+0x101 / map+0x234 <
    /// map+4096), so si_code must be ACCERR(2) -- a MAPERR(1)
    /// would mean the VMA itself was gone. Both deliveries
    /// carry code=2; no code=1 mark exists anywhere.
    #[test]
    fn accerr_class_both_probes() {
        let log = read_anchor(LOG);
        let init = read_anchor(INIT_C);
        let uart = read_anchor(UART_H);
        for (i, dlv) in log
            .lines()
            .filter(|l| l.contains("w25mm dlv sig="))
            .enumerate()
        {
            assert!(dlv.contains("sig=11"), "dlv{i} not SIGSEGV");
            assert!(dlv.contains("sno=11"), "dlv{i} si_signo != 11");
            assert!(dlv.contains("code=2"), "dlv{i} not ACCERR");
        }
        // The probes fault inside the VMA: addresses derived
        // from the map mark stay within [map, map+4096).
        let map = hex64(
            log.lines().find(|l| l.contains("w25mm map ptr=")).unwrap(),
            "ptr=",
        );
        for dlv in log.lines().filter(|l| l.contains("w25mm dlv sig=")) {
            let addr = hex64(dlv, "addr=");
            assert!(addr >= map && addr < map + 4096, "probe outside VMA");
        }
        // No MAPERR delivery was claimed or observed.
        assert_eq!(
            log.lines()
                .filter(|l| l.contains("w25mm") && l.contains("code=1"))
                .count(),
            0,
            "a MAPERR mark exists"
        );
        // The persona's constants + siginfo layout decode are
        // the real ABI values.
        for needle in [
            "#define W25_SIGSEGV 11",
            "#define W25_SA_SIGINFO   0x00000004ul",
            "#define W25_SA_RESTORER  0x04000000ul",
            "#define W25_SEGV_MAPERR 1",
            "#define W25_SEGV_ACCERR 2",
        ] {
            assert!(uart.contains(needle), "uart.h missing {needle}");
        }
        // si_signo @0 / si_code @8 (int) / si_addr @16 (u64):
        // the handler's si[0]/si[2]/sa[2] decode.
        for needle in ["si[0]", "si[2]", "sa[2]"] {
            assert!(init.contains(needle), "handler decode missing {needle}");
        }
    }

    /// The faults went through the guest's real #PF path, not
    /// a VMM short-circuit: three `reason=0x0` exception exits
    /// carry the raw CR2 quals (0x..c000 demand, ..c101 load,
    /// ..c234 store); the kernel reflects vector 14 with the
    /// guest CR2 shadow restored inside the interrupts-off
    /// entry window; the persona emits `dlv` from inside its
    /// SA_SIGINFO handler (vmm code never writes the mark).
    #[test]
    fn real_guest_pf_path() {
        let log = read_anchor(LOG);
        // Exactly the three lane faults exit on this map page.
        let quals: Vec<u64> = log
            .lines()
            .filter(|l| l.contains("reason=0x0"))
            .map(|l| hex64(l, "qual=0x"))
            .collect();
        let in_page: Vec<u64> = quals
            .iter()
            .copied()
            .filter(|q| (0x7fb0c733c000..0x7fb0c733d000).contains(q))
            .collect();
        assert_eq!(
            in_page,
            vec![0x7fb0c733c000, 0x7fb0c733c101, 0x7fb0c733c234],
            "lane #PF exits on the map page"
        );
        for needle in [
            "[HYP] VM-exit reason=0x0 qual=0x7fb0c733c000 rip=0x401607 -> stop",
            "[HYP] VM-exit reason=0x0 qual=0x7fb0c733c101 rip=0x401733 -> stop",
            "[HYP] VM-exit reason=0x0 qual=0x7fb0c733c234 rip=0x4017f8 -> stop",
        ] {
            assert!(log.contains(needle), "missing exit {needle}");
        }
        // Kernel machinery: the vector-14 exit stashes the raw
        // qualification; the next entry restores guest CR2 in
        // the interrupts-off window; reported_exception re-arms
        // the vector + error code for injection.
        let vmx = read_anchor(VMXRUN_RS);
        for needle in [
            "VmExit::Exception { vector: 14",
            "(*vcpu).reported_pf_qual = Some(record.qualification)",
            "let guest_cr2 = unsafe { (*vcpu).reported_pf_qual };",
            "vmx::write_cr2(cr2);",
            "without_interrupts",
            "reported_exception",
        ] {
            assert!(vmx.contains(needle), "vmxrun missing {needle}");
        }
        // The dlv marks are guest emits: every dlv line carries
        // the uart mirror's `[guest]` prefix, and the vmm code
        // only counts the mark -- it never emits it.
        for l in log.lines().filter(|l| l.contains("w25mm dlv sig=")) {
            assert!(
                l.contains("[guest] veridian-ldd guest: w25mm dlv"),
                "dlv not a guest emit: {l}"
            );
        }
        let leg = read_anchor(LEG_RS);
        let init = read_anchor(INIT_C);
        assert!(
            init.contains("w25mm dlv sig="),
            "persona lost the in-handler emit"
        );
        assert!(
            !leg.contains("w25mm dlv sig="),
            "vmm_smoke emits the dlv mark"
        );
    }

    /// The `w25mm done` census recounts the committed marks
    /// field-by-field: each of the 8 fields equals the live
    /// mark count in this carrier; the line prints after the
    /// `w25fx done` sibling ledger and is the last w25mm line.
    #[test]
    fn census_live_and_exact() {
        let log = read_anchor(LOG);
        let census = log
            .lines()
            .find(|l| l.contains("w25mm done:"))
            .expect("census line");
        for (name, needle) in [
            ("ins=", "w25mm ins rc="),
            ("map=", "w25mm map ptr="),
            ("dmd=", "w25mm dmd w0="),
            ("ptn=", "w25mm ptn rc="),
            ("dlv=", "w25mm dlv sig="),
            ("adr=", "w25mm adr n="),
            ("rw2=", "w25mm rw2 rc="),
            ("unm=", "w25mm unm rc="),
        ] {
            assert_eq!(
                field(census, name) as usize,
                log.matches(needle).count(),
                "census {name} != counted {needle}"
            );
        }
        // Census sits after the w25fx sibling ledger and is the
        // last w25mm emission; the `all` aggregate precedes it.
        let i_fx = line_idx(&log, "w25fx done:");
        let i_mm = line_idx(&log, "w25mm done:");
        let i_all = line_idx(&log, "w25mm all ins=");
        assert!(i_all < i_mm, "all after census");
        assert!(i_fx < i_mm, "census before w25fx ledger");
        let last_w25mm = log
            .lines()
            .enumerate()
            .filter(|(_, l)| l.contains("w25mm"))
            .map(|(i, _)| i)
            .last()
            .unwrap();
        assert_eq!(last_w25mm, i_mm, "a w25mm line follows the census");
    }

    /// The `all` aggregate derives every field from a recorded
    /// event -- each stage's syscall rc or verdict, the
    /// handler's own delivery count -- and `ok=1` is their
    /// conjunction; the committed line carries the derived
    /// values verbatim.
    #[test]
    fn all_fields_derived() {
        let init = read_anchor(INIT_C);
        for needle in [
            "ok = rc_act == 0 && map != 0 && dmd_ok && rc_ptn == 0",
            "w25mm_hit == 2 && adr0_ok && adr1_ok && rw2_ok &&",
            "rc_unm == 0;",
            "(unsigned long)(rc_act == 0)",
            "(unsigned long)(map != 0)",
            "(unsigned long)dmd_ok",
            "(unsigned long)(rc_ptn == 0)",
            "(unsigned long)w25mm_hit",
            "(unsigned long)(adr0_ok + adr1_ok)",
            "(unsigned long)rw2_ok",
            "(unsigned long)(rc_unm == 0)",
            "(unsigned long)ok",
        ] {
            assert!(init.contains(needle), "all derive missing {needle}");
        }
        let log = read_anchor(LOG);
        let all = log
            .lines()
            .find(|l| l.contains("w25mm all ins="))
            .expect("all line");
        assert_eq!(field(all, "seg="), 2, "seg != deliveries");
        assert_eq!(field(all, "adr="), 2, "adr != verdicts");
        assert_eq!(field(all, "ok="), 1, "ok != 1");
    }

    /// A stubbed leg cannot pass: the persona park-kills after
    /// each `<stage> fail` abort mark (so every later stage's
    /// mark simply never exists), `dlv` is emitted only from
    /// inside the live handler (a suppressed fault shrinks it),
    /// `all` is emitted only after `unm`, and the census's two
    /// counting sites both arm the same scans + exclusions.
    #[test]
    fn census_cannot_pass_stubbed() {
        let leg = read_anchor(LEG_RS);
        let init = read_anchor(INIT_C);
        // Eight counters + eight scans at both counting sites.
        for c in [
            "let mut w25mm_ins = 0u64;",
            "let mut w25mm_map = 0u64;",
            "let mut w25mm_dmd = 0u64;",
            "let mut w25mm_ptn = 0u64;",
            "let mut w25mm_dlv = 0u64;",
            "let mut w25mm_adr = 0u64;",
            "let mut w25mm_rw2 = 0u64;",
            "let mut w25mm_unm = 0u64;",
        ] {
            assert!(leg.contains(c), "counter decl missing {c}");
        }
        for n in [
            "w25mm ins ",
            "w25mm map ",
            "w25mm dmd ",
            "w25mm ptn ",
            "w25mm dlv ",
            "w25mm adr ",
            "w25mm rw2 ",
            "w25mm unm ",
        ] {
            assert_eq!(
                leg.matches(&format!("contains(\"{n}\")")).count(),
                2,
                "{n} scan missing a site"
            );
        }
        // The rc stages exclude their fail marks at both sites.
        for f in ["ins fail", "map fail", "ptn fail", "rw2 fail", "unm fail"] {
            assert!(
                leg.matches(&format!("\"{f}\"")).count() >= 2,
                "{f} exclusion missing a site"
            );
        }
        // Park-kill: the four real fail marks exist and each
        // abort parks the chain dead -- nothing after it can
        // emit.
        for f in [
            "w25mm ins fail\\n",
            "w25mm map fail\\n",
            "w25mm ptn fail\\n",
            "w25mm rw2 fail\\n",
        ] {
            assert!(init.contains(f), "persona fail mark missing {f}");
        }
        assert!(init.contains("park();"), "persona lost park-kill");
        // `all` emits only after the last stage.
        assert!(
            line_idx(&init, "w25mm unm rc=") < line_idx(&init, "w25mm all ins="),
            "all not after unm"
        );
        // The esc latches make a non-faulting probe flip its adr
        // verdict to 0 even if a mark still prints.
        assert!(init.contains("esc0 = 1;"));
        assert!(init.contains("esc1 = 1;"));
    }

    /// The heal `35c5a61cc` was a pure re-aim: exactly the four
    /// declared files (loader band + lib.rs arm + the two audit
    /// needle re-aims), and the tip loader carries the fused
    /// union measurement with a live arm recount.
    #[test]
    fn heal_was_pure_reaim() {
        let heal = diff_names("f24404072", "35c5a61cc", &[]);
        assert_eq!(
            heal,
            vec![
                "init/src/loader.rs".to_string(),
                "kernel/tests/r01a-host/src/lib.rs".to_string(),
                "kernel/tests/r01a-host/src/r_audit_merge24.rs".to_string(),
                "kernel/tests/r01a-host/src/r_audit_merge32.rs".to_string(),
            ],
            "heal touched undeclared files: {heal:?}"
        );
        // The heal tip's surfaces are frozen at `35c5a61cc`:
        // later unions re-aim `limit`/the census arm forward,
        // so the pins read the heal commit itself.
        let loader = git_show("35c5a61cc", LOADER_RS);
        for needle in [
            "limit: 4025",
            "demand 137",
            "Re-aim (union w25-mount-fs + w25-fileio-persist + w25-mmap-fault)",
        ] {
            assert!(loader.contains(needle), "loader missing {needle}");
        }
        assert_eq!(loader.lines().count(), 5_206, "heal-tip recount != 5206");
        let lib = git_show("35c5a61cc", LIB_RS);
        assert!(lib.contains("\"init/src/loader.rs\" => 5_206"));
    }

    /// The impl pin's `stage_span_reaimed` is red at the merged
    /// tip by the sanctioned union-supersession class: it
    /// asserts the lane's own measurement (`limit: 4027`,
    /// 122 PT_LOAD (98+13+11), demand 139) while the heal
    /// re-measured the fused union to `limit: 4025` (120
    /// PT_LOAD, demand 137). Expected-red, not a defect.
    #[test]
    fn impl_stage_span_superseded_class() {
        let pin = read_anchor(IMPL_PIN);
        assert!(
            pin.contains("limit: 4027") && pin.contains("122 PT_LOAD (98+13+11)"),
            "impl pin no longer asserts its lane-tip literals"
        );
        let loader = git_show("35c5a61cc", LOADER_RS);
        assert!(loader.contains("limit: 4025"));
        assert!(!loader.contains("limit: 4027"));
    }

    /// Impl merge scope: window `0145bbc33..f24404072`
    /// production delta is exactly the declared 5-file set --
    /// zero kernel/src/shared bytes; impl deliverables present;
    /// this rev lane authored zero production bytes.
    #[test]
    fn impl_scope_and_lane_bookkeeping() {
        let prod = diff_names(
            "0145bbc33",
            "f24404072",
            &["kernel/src", "shared", "init", "vmm_smoke", "tools"],
        );
        assert_eq!(
            prod,
            vec![
                "init/src/loader.rs".to_string(),
                "tools/linux-guest/pack-w25-mmap-initramfs.sh".to_string(),
                "tools/linux-guest/src/w25-mmap-init.c".to_string(),
                "tools/linux-guest/src/w25-mmap-uart.h".to_string(),
                "vmm_smoke/src/linux_leg.rs".to_string(),
            ],
            "impl merge touched undeclared production: {prod:?}"
        );
        for path in [LANE_DOC, LANE_SIDECAR, IMPL_PIN, LOG, LOG_CMD] {
            assert!(
                repo_root().join(path).exists(),
                "missing impl deliverable {path}"
            );
        }
        let tracker = read_anchor(TRACKER);
        assert!(tracker.contains("| w25-mmap-fault |"));
        let lib = read_anchor(LIB_RS);
        assert!(lib.contains("\"r_w25_mmap_fault\""));
        assert!(lib.contains("| w25-mmap-fault |"));
        let gi = read_anchor(GITIGNORE);
        assert!(gi.contains("!kernel/logs/w25-mmap-fault/**/*.log"));
        assert!(gi.contains("!kernel/logs/w25-mmap-fault/**/*.txt"));
        // This rev lane authored zero production bytes. The
        // window opens at the integration tip the lane sits on
        // (`1fa3fa2b9` -- the union advanced past `35c5a61cc`
        // mid-review); integrators re-aim the base forward on
        // merge per convention.
        let rev = diff_names(
            "1fa3fa2b9",
            "b59fc9cb2c79c15c19209d7788366ceb207787e6",
            &["kernel/src", "shared", "init", "vmm_smoke", "tools"],
        );
        assert!(
            rev.is_empty(),
            "rev lane authored production bytes: {rev:?}"
        );
    }

    /// Boundaries named honestly: no MAPERR claim (the probes
    /// sit inside the VMA and no code=1 mark exists);
    /// rt_sigreturn is defined-but-unexercised -- the handler
    /// siglongjmps over the frame (POSIX-legal) and the mask
    /// restore inside siglongjmp is what keeps SIGSEGV
    /// deliverable for probe 2; `seg` is the w25sig-family
    /// field name for the handler's own delivery count; the
    /// w25mz hush marks are a separate uncounted prefix.
    #[test]
    fn boundary_named_honest() {
        let log = read_anchor(LOG);
        let init = read_anchor(INIT_C);
        let doc = read_anchor(LANE_DOC);
        // No MAPERR delivery claimed.
        assert_eq!(
            log.lines().filter(|l| l.contains("code=1")).count(),
            0,
            "a code=1 mark exists"
        );
        // rt_sigreturn declared unexercised in-doc and unwired
        // in-code (restorer present, siglongjmp used).
        assert!(doc.contains("siglongjmp") || doc.contains("rt_sigreturn"));
        assert!(init.contains("w25_siglongjmp(&w25mm_jb, 1);"));
        assert!(init.contains("static void w25mm_restorer(void)"));
        // `seg` naming is the w25sig census family convention.
        let sig = log
            .lines()
            .find(|l| l.contains("w25sig done:"))
            .expect("w25sig census");
        assert!(sig.contains("seg="), "sibling census lacks seg=");
        // The hush prefix is disjoint: no w25mz line carries a
        // w25mm census needle.
        assert_eq!(log.matches("w25mz").count(), 3, "hush marks drifted");
    }

    /// Rev-lane bookkeeping: review doc, evidence slices,
    /// source audit, suite-diff, sidecar, TRACK-U END row,
    /// lib.rs x3 admits, .gitignore negation, US-ASCII.
    #[test]
    fn rev_lane_bookkeeping() {
        for path in [
            REVIEW_DOC,
            "kernel/logs/rev-w25-mmap-fault/evidence-slices.log",
            "kernel/logs/rev-w25-mmap-fault/source-audit.log",
            "kernel/logs/rev-w25-mmap-fault/suite-failed-diff.txt",
            SIDECAR,
        ] {
            assert!(
                repo_root().join(path).exists(),
                "missing deliverable {path}"
            );
        }
        let lib = read_anchor(LIB_RS);
        assert!(lib.contains("\"r_rev_w25_mmap_fault\""));
        assert!(lib.contains("| w25-mmap-fault-rev |"));
        let tracker = read_anchor(TRACKER);
        assert!(tracker.contains("| w25-mmap-fault-rev |"));
        assert!(tracker.contains("| w25-mmap-fault |"));
        let gi = read_anchor(GITIGNORE);
        assert!(
            gi.contains("!kernel/logs/rev-w25-mmap-fault/"),
            ".gitignore missing rev log negation"
        );
        assert!(successor_admits("pub mod r_rev_w25_mmap_fault;"));
        assert!(successor_admits("| w25-mmap-fault-rev |"));
        let sidecar = read_anchor(SIDECAR);
        assert!(
            sidecar.contains("test result:"),
            "rev sidecar missing the committed suite result"
        );
        assert!(read_anchor(SELF_RS).is_ascii(), "pin file US-ASCII");
        assert!(read_anchor(REVIEW_DOC).is_ascii(), "review doc US-ASCII");
        assert!(read_anchor(SIDECAR).is_ascii(), "rev sidecar US-ASCII");
        let _ = anchor_path(SELF_RS);
    }

    // --- B. defect pins: assert the FIXED state, expected-red
    //        until a corr lane heals the impl surfaces ---

    /// F-W25MM-REV-1 (n): the lane doc + TRACK-U impl row claim
    /// the `<stage> fail` exclusions mean "an aborted leg can
    /// never count as its stage" -- false: each rc stage's mark
    /// emits unconditionally BEFORE the fail check (rc clamped
    /// to 0), so an aborted stage DOES count its emit; the
    /// exclusion only dedups the separate fail mark. The real
    /// abort guards are the park-kill and `all`'s derived
    /// fields. FIXED: both surfaces name the emit/dedup
    /// semantics, not "can never count".
    #[test]
    fn defect_n_w25mm_rev1_aborted_leg_overclaim() {
        let doc = read_anchor(LANE_DOC);
        let tracker = read_anchor(TRACKER);
        let init = read_anchor(INIT_C);
        let leg = read_anchor(LEG_RS);
        // Re-anchors (stay green): the unconditional rc emit
        // precedes the fail check, and the exclusions really
        // exist at both counting sites (the machinery is
        // correct -- only the wording overclaims).
        assert!(init.contains("w25mm ins rc="));
        assert!(init.contains("w25mm ins fail\\n"));
        assert!(
            line_idx(&init, "w25mm ins rc=") < line_idx(&init, "w25mm ins fail"),
            "fail check precedes the rc emit"
        );
        assert!(leg.contains("ins fail"), "exclusion arm gone");
        // FIXED: BOTH carrying surfaces drop the overclaim or
        // name what the exclusion actually does (the stage's own
        // emit counts; the exclusion only dedups the fail mark).
        let row = tracker
            .lines()
            .find(|l| l.starts_with("| w25-mmap-fault |"))
            .expect("impl tracker row");
        let doc_fixed = !doc.contains("aborted leg can never count")
            || doc.contains("fail mark can never count")
            || doc.contains("dedups the fail mark")
            || doc.contains("counts its emit");
        let row_fixed = !row.contains("aborted leg can never count")
            || row.contains("fail mark excluded only")
            || row.contains("dedups the fail mark");
        assert!(
            doc_fixed && row_fixed,
            "F-W25MM-REV-1 unfixed: 'aborted leg can never count \
             as its stage' still claimed -- the stage's own rc \
             emit counts; the exclusion only dedups the fail mark"
        );
    }

    /// F-W25MM-REV-2 (n): the census carries a `unm fail`
    /// exclusion for a mark the persona never emits (`unm` is
    /// the only rc stage with no fail mark -- the w25sg
    /// siblings carry per-stage fail marks), so the exclusion
    /// is dead code; and a failed munmap prints `unm rc=0`
    /// verbatim indistinguishable from success at mark level
    /// (the `rc_unm < 0 ? 0` clamp) -- only `all`'s derived
    /// `unm=` field would show 0. FIXED: the persona emits an
    /// `unm fail` abort mark (family parity, making the
    /// exclusion live) or the mark carries a verdict field.
    #[test]
    fn defect_n_w25mm_rev2_unm_fail_dead_exclusion() {
        let init = read_anchor(INIT_C);
        let leg = read_anchor(LEG_RS);
        // Re-anchors (stay green): the `unm fail` exclusion
        // exists in the census and the `w25mm unm rc=` emit is
        // still the mark the ledger counts.
        assert!(leg.contains("unm fail"), "unm exclusion arm gone");
        assert!(init.contains("w25mm unm rc="), "unm emit gone");
        // FIXED: an `unm fail` abort mark (family parity) or a
        // verdict field on the emit.
        let fixed = init.contains("w25mm unm fail")
            || init.contains("unm ok=")
            || init.contains("w25mm unm rc=%ld")
            || !init.contains("rc_unm < 0 ? 0");
        assert!(
            fixed,
            "F-W25MM-REV-2 unfixed: `unm fail` exclusion still \
             dead code and `unm rc=` still prints 0 on failure"
        );
    }
}
