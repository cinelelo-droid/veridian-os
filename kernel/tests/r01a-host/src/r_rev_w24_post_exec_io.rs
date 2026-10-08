//! Lane `rev-w24-post-exec-io`: the hostile independent review of
//! `w24-post-exec-io` (impl `652e96c5e`, merged into
//! `wave1/integration` at `ee44fefe5`). Verdict: **REVISE** --
//! 0 critical / 0 major / 4 minor / 2 notes. Review doc
//! `docs/reviews/REVIEW-W24-POST-EXEC-IO.md`; evidence
//! `kernel/logs/rev-w24-post-exec-io/`.
//!
//! Green re-derivation pins cover the claims that held up: the
//! `staged_inject_tail` strand diagnosis (injchk `(ok, ok)` at the
//! bound, `w16 def` never printed, `defer=0`, `ks=1`, zero
//! entry-fails, the dead-park `2048 polls` with
//! `wake_deliveries=0`), the kernel consume machinery the
//! diagnosis names verbatim in source (exception-commit demote
//! of a parked `>=32` head, 32-park aging demote, `h>=32 &&
//! fresh` rotation, tail-pop on an empty head), the `w24_reirq`
//! mechanism wiring (last `(addr,data)` re-latch gated on
//! `ISR_QUEUE`, stride 16, cap 8, four transports), the refusal
//! `w15_inj_in_flight` mark, the FIXED carrier evidence
//! (reirq census, reposted-vector `ok=1` commits, zero
//! `w15 park bound:`, the cf9 door chain to `SYS_VM_RESET
//! gen=1`), the honest PARTIAL (no `w14 done:` echo, the gen-2
//! exit-free residual freeze), the reverted probe instruments,
//! the uart-consistency re-derivation (`thr=13119 dllwr=3
//! lcr=0x13`, last IER arm `0x7`, `rx_delivered=583`), the impl's
//! zero-kernel-bytes scope, and both carriers' exact sha256 +
//! line-count + exit-census identities.
//!
//! Six `defect_*` pins assert the corrected states and stay
//! expected-red until a corr lane heals them:
//!
//! - `defect_m_w24pei_rev1_exit_count_off_by_one` -- "exactly
//!   41 counted exits ... advancing userspace rips" (doc claim
//!   2 + TRACK-U) is falsified on the frozen probe carrier:
//!   the commit-to-hlt window carries 42 `reason=0x0` exits,
//!   41 at userspace rips plus one at kernel rip
//!   `0xffffffff822ac270` (CPL0 #PF, err=0x2). FIXED: doc and
//!   TRACK-U name the real count and the kernel-rip exit.
//! - `defect_m_w24pei_rev2_reirq_window_and_con_vector` --
//!   "32 `w24 reirq` prints ... inside the canonical bound's
//!   own exit window" + "con `v=0x22` x8" (doc + TRACK-U):
//!   the release carrier carries 29 reposts inside the bound
//!   park + 3 in an early pre-conprobe park, and con reposted
//!   `v=0x21` once + `v=0x22` seven times -- never `v=0x22`
//!   x8. FIXED: doc and TRACK-U name the true census.
//! - `defect_m_w24pei_rev3_probe_run_garble_never_arrived` --
//!   "On the BROKEN probe/canonical runs the `cf9rst` exec
//!   line arrived byte-garbled": the committed probe carrier
//!   carries NO cf9 exec line at all (the garbled remnant is
//!   release-carrier-only). FIXED: the doc names that the
//!   exec never arrived on the broken run.
//! - `defect_m_w24pei_rev4_conprobe_done_x1` -- TRACK-U
//!   "`w21 conprobe done` x2": the release carrier carries it
//!   exactly once (gen-1; gen-2 froze mid-dump). FIXED: the
//!   row names x1 / gen-1-only.
//! - `defect_n_w24pei_rev5_gen2_svc_err_unnamed` -- the
//!   "kept retiring across the reset" narration elides the
//!   gen-2 `w11 svc err` at release 344751. FIXED: the doc
//!   names the errored submission.
//! - `defect_n_w24pei_rev6_present_lines_gen1_only` --
//!   "Device enumeration intact on both gens" cites
//!   `present:` lines that exist only on gen-1; gen-2's
//!   intactness is activity-evidenced. FIXED: the doc scopes
//!   the cited evidence.

#[cfg(test)]
mod tests {
    use crate::source_pins::{read_anchor, repo_root};
    use crate::successor_admits;
    use std::process::Command;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_rev_w24_post_exec_io.rs";
    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const VM_RS: &str = "kernel/src/vm.rs";
    const VMXRUN_RS: &str = "kernel/src/arch/x86_64/vmxrun.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const LANE_DOC: &str = "docs/tracku/W24_POST_EXEC_IO.md";
    const LANE_SIDECAR: &str = "kernel/logs/solo-integration/w24-post-exec-io.cmd.txt";
    const IMPL_PIN: &str = "kernel/tests/r01a-host/src/r_w24_post_exec_io.rs";
    const REVIEW_DOC: &str = "docs/reviews/REVIEW-W24-POST-EXEC-IO.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/rev-w24-post-exec-io.cmd.txt";
    const GITIGNORE: &str = ".gitignore";
    const CARRIER_LOG: &str = "kernel/logs/w24-post-exec-io/carrier-release.host-smp1-m768.log";
    const CARRIER_CMD: &str = "kernel/logs/w24-post-exec-io/carrier-release.host-smp1-m768.cmd.txt";
    const PROBE_LOG: &str = "kernel/logs/w24-post-exec-io/carrier-probe.host-smp1-m768.log";
    const PROBE_CMD: &str = "kernel/logs/w24-post-exec-io/carrier-probe.host-smp1-m768.cmd.txt";

    /// The committed log's lines that contain `prefix`.
    fn log_lines<'a>(log: &'a str, prefix: &str) -> Vec<&'a str> {
        log.lines().filter(|l| l.contains(prefix)).collect()
    }

    /// Line-numbered (0-based) matches of `needle` in `src`.
    fn line_hits(src: &str, needle: &str) -> Vec<usize> {
        src.lines()
            .enumerate()
            .filter(|(_, l)| l.contains(needle))
            .map(|(i, _)| i)
            .collect()
    }

    /// The last line carrying `marker`, for run-end censuses.
    fn last_census<'a>(log: &'a str, marker: &str) -> &'a str {
        log.lines()
            .filter(|l| l.contains(marker))
            .last()
            .unwrap_or("")
    }

    /// Pull `key=value` fields out of one census line and parse
    /// the value for `want` as u64 -- first number of a list
    /// field.
    fn census_field_u64(line: &str, want: &str) -> Option<u64> {
        for tok in line.split_whitespace() {
            if let Some((k, v)) = tok.split_once('=') {
                if k == want {
                    return v.split(',').next()?.parse::<u64>().ok();
                }
            }
        }
        None
    }

    /// COM1 byte stream: every `[guest]` payload concatenated --
    /// the shared UART interleaves writers mid-line, so guest
    /// needles are subsequences of this stream.
    fn com1_stream(log: &str) -> String {
        let mut s = String::new();
        for l in log.lines() {
            if let Some(i) = l.find("[guest] ") {
                s.push_str(&l[i + 8..]);
                s.push('\n');
            }
        }
        s
    }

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

    /// The TRACK-U row text for `label` (single-line rows).
    fn tracku_row<'a>(tracker: &'a str, label: &str) -> &'a str {
        tracker.lines().find(|l| l.starts_with(label)).unwrap_or("")
    }

    // --- A. green re-derivation pins -----------------------

    /// Carrier identity: both committed `.cmd.txt` files carry
    /// the sha256 + line-count identities the TRACK-U row cites
    /// (probe 3d6261f5.. / 340,209 lines; release c3417c59.. /
    /// 607,133 lines), and the reason-line censuses match the
    /// row's "~60,035" / "~109,125" exit claims exactly.
    #[test]
    fn carrier_identity_and_exit_censuses() {
        let probe = read_anchor(PROBE_LOG);
        let release = read_anchor(CARRIER_LOG);
        assert_eq!(
            probe.lines().count(),
            340_209,
            "probe carrier line count drifted"
        );
        assert_eq!(
            release.lines().count(),
            607_133,
            "release carrier line count drifted"
        );
        let pcmd = read_anchor(PROBE_CMD);
        assert!(
            pcmd.contains("3d6261f5a0787a9ed9f5ed294ed4c205dadd9616d0a18baa2c6e79c4a4682cc7"),
            "probe cmd.txt missing its log sha256"
        );
        let rcmd = read_anchor(CARRIER_CMD);
        assert!(
            rcmd.contains("c3417c59f0d9ab704e4029d83fbeab90d10e38a2690c901271090dec2c77c477"),
            "release cmd.txt missing its log sha256"
        );
        assert_eq!(
            log_lines(&probe, "VM-exit reason=").len(),
            60_035,
            "probe exit census drifted"
        );
        assert_eq!(
            log_lines(&release, "VM-exit reason=").len(),
            109_125,
            "release exit census drifted"
        );
    }

    /// (a) The strand diagnosis' wire facts, verbatim on the
    /// probe carrier: injchk `(ok, ok)` at the bound (both probe
    /// injects commit -- `staged_inject`/`pending_vector` empty
    /// both ways), `w16 def` never printed, the door refused no
    /// commit all run (`defer=0`), the guest's own vecirq ledger
    /// saw the vector once (`ks=1`), and the bound census names
    /// dd `st=0x102` behind pid1 `ax=0x3d` (wait4).
    #[test]
    fn strand_door_occupancy_verdict_verbatim() {
        let log = read_anchor(PROBE_LOG);
        let inj = line_hits(&log, "w24 injchk");
        assert_eq!(inj.len(), 2, "injchk probe census drifted");
        let lines: Vec<&str> = log.lines().collect();
        assert!(lines[inj[0]].contains("v=0x78 r=ok"));
        assert!(lines[inj[1]].contains("v=0xe r=ok"));
        assert_eq!(
            line_hits(&log, "w16 def ").len(),
            0,
            "the tail-requeue branch printed on the probe run"
        );
        let intx = last_census(&log, "w16intx done:");
        assert_eq!(
            census_field_u64(intx, "defer"),
            Some(0),
            "a door commit refused on the probe run"
        );
        let vec = last_census(&log, "w21 vecirq v=0x25");
        assert_eq!(
            census_field_u64(vec, "ks"),
            Some(1),
            "the guest's vecirq ledger saw 0x25 more than once"
        );
        let w15 = last_census(&log, "w15 done: halt_entries");
        assert_eq!(census_field_u64(w15, "wake_deliveries"), Some(0));
        let dd = last_census(&log, "w16 task pid=60");
        assert!(dd.contains("st=0x102"), "dd not in D-state: {dd}");
        let pid1 = last_census(&log, "w16 pid1 ptregs");
        assert!(pid1.contains("ax=0x3d"), "pid1 not in wait4: {pid1}");
    }

    /// (a) The exception-storm window re-derived at line
    /// precision: between the `vec=0x25` commit (`exits=60025
    /// ok=1`) and the parking hlt at `rip=0xffffffff822b56ce`
    /// there are exactly 42 `reason=0x0` exits -- 41 at
    /// userspace rips plus one CPL0 #PF at
    /// `0xffffffff822ac270`. This re-derivation is the carrier
    /// truth the doc's "exactly 41 ... userspace rips" misses;
    /// the defect pin below asserts the corrected doc state.
    #[test]
    fn exception_storm_window_rederived() {
        let log = read_anchor(PROBE_LOG);
        let commit = *line_hits(&log, "w10 inject vec=0x25 exits=60025 ok=1")
            .last()
            .expect("the 0x25 commit print missing");
        let hlt = line_hits(&log, "VM-exit reason=0xc")
            .into_iter()
            .filter(|&i| log.lines().nth(i).unwrap_or("").contains("822b56ce"))
            .last()
            .expect("the parking hlt missing");
        let storms: Vec<&str> = log
            .lines()
            .skip(commit + 1)
            .take(hlt - commit - 1)
            .filter(|l| l.contains("VM-exit reason=0x0"))
            .collect();
        assert_eq!(storms.len(), 42, "storm-exit census drifted");
        let user = storms
            .iter()
            .filter(|l| !l.contains("rip=0xffffffff"))
            .count();
        assert_eq!(user, 41, "userspace-rip share drifted");
        let kernel = storms
            .iter()
            .filter(|l| l.contains("rip=0xffffffff822ac270"))
            .count();
        assert_eq!(kernel, 1, "the kernel-rip #PF count drifted");
        // The parking hlt is the last exit in the window -- the
        // bound's own `w15 park bound:` print follows it.
        assert!(hlt > commit);
        let bound = *line_hits(&log, "w15 park bound: 2048 polls")
            .first()
            .expect("the dead-park print missing");
        assert!(bound > hlt, "bound printed before the hlt");
    }

    /// (a)/(d) The dead-park census verbatim on the probe
    /// carrier: `w15 park bound: 2048 polls`, the bound lapic
    /// dump (`pend=0 dl=0 fires=25315 duela=59957`), the run-end
    /// `w23 done` (`due=25315 fires=25315 apolls=0`), and the
    /// `w23 rte` empty-latch read (`pend=0x0x0 irr=0x0x0`).
    #[test]
    fn dead_park_census_verbatim() {
        let log = read_anchor(PROBE_LOG);
        assert!(
            log.contains("w15 park bound: 2048 polls without a deliverable vector if=1"),
            "bound text drifted"
        );
        let lapic = last_census(&log, "w24 lapic lvtt=");
        for (k, v) in [
            ("pend", 0u64),
            ("dl", 0),
            ("fires", 25_315),
            ("duela", 59_957),
        ] {
            assert_eq!(census_field_u64(lapic, k), Some(v), "lapic {k}");
        }
        let w23 = last_census(&log, "w23 done:");
        for (k, v) in [("due", 25_315u64), ("fires", 25_315), ("apolls", 0)] {
            assert_eq!(census_field_u64(w23, k), Some(v), "w23 {k}");
        }
        assert!(
            log.contains("w23 rte: pend=0x0x0 irr=0x0x0"),
            "the bound rte read drifted"
        );
    }

    /// (b) The FIXED carrier's repost census at line precision:
    /// 32 `w24 reirq` prints total -- blk x8 `v=0x25`, net x8
    /// `v=0x29`, rng x8 `v=0x24`, con x8 = `v=0x21` x1 +
    /// `v=0x22` x7 -- with 29 inside the canonical bound's own
    /// park (after `w21 conprobe done`) and 3 in an early
    /// pre-conprobe park. This is the carrier truth the doc's
    /// "inside the canonical bound's own exit window ... con
    /// `v=0x22` x8" misses; the defect pin asserts the fix.
    #[test]
    fn repost_census_rederived() {
        let log = read_anchor(CARRIER_LOG);
        let reirq = line_hits(&log, "w24 reirq");
        assert_eq!(reirq.len(), 32, "reirq print census drifted");
        let lines: Vec<&str> = log.lines().collect();
        for (dev, vec, want) in [
            ("blk", "v=0x25", 8usize),
            ("net", "v=0x29", 8),
            ("rng", "v=0x24", 8),
            ("con", "v=0x22", 7),
            ("con", "v=0x21", 1),
        ] {
            let got = reirq
                .iter()
                .filter(|&&i| {
                    lines[i].contains(&format!("w24 reirq {dev}")) && lines[i].contains(vec)
                })
                .count();
            assert_eq!(got, want, "reirq {dev} {vec} census drifted");
        }
        let conprobe = *line_hits(&log, "w21 conprobe done")
            .first()
            .expect("conprobe done missing");
        let (early, late): (Vec<usize>, Vec<usize>) = reirq.iter().partition(|&&i| i < conprobe);
        assert_eq!(early.len(), 3, "early-park reirq census drifted");
        assert_eq!(late.len(), 29, "bound-window reirq census drifted");
    }

    /// (b) The FIXED carrier's verbatim close: every reposted
    /// vector committed `ok=1`, zero `w15 park bound:` lines,
    /// and the cf9 door chain on the wire -- byte-garbled
    /// remnant, then `p=0xcf9 rd`/`wr v=0x2`/`wr v=0xe` ->
    /// `w17r reset req cf9` -> `SYS_VM_RESET gen=1` -- plus the
    /// LAPIC timer `vec=0xec` commits.
    #[test]
    fn fixed_carrier_close_verbatim() {
        let log = read_anchor(CARRIER_LOG);
        assert_eq!(
            line_hits(&log, "w15 park bound:").len(),
            0,
            "the dead-park re-formed on the fixed carrier"
        );
        for v in ["0x25", "0x29", "0x24", "0x22", "0x21", "0xec"] {
            let commits = log_lines(&log, &format!("w10 inject vec={v} "));
            assert!(
                commits.iter().any(|l| l.contains("ok=1")),
                "vec={v} never committed ok=1"
            );
        }
        let lines: Vec<&str> = log.lines().collect();
        let garbled = *line_hits(&log, "can't access w21ctf9")
            .first()
            .expect("garbled exec remnant missing");
        let rd = *line_hits(&log, "w21rst door p=0xcf9 rd @exit=60932")
            .first()
            .expect("cf9 door read missing");
        assert!(garbled < rd, "door read before the garbled exec");
        assert!(lines[rd..]
            .iter()
            .take(40)
            .any(|l| l.contains("w21rst door p=0xcf9 wr v=0x2")));
        assert!(lines[rd..]
            .iter()
            .take(40)
            .any(|l| l.contains("w21rst door p=0xcf9 wr v=0xe")));
        assert!(lines[rd..]
            .iter()
            .take(40)
            .any(|l| l.contains("w17r reset req cf9")));
        assert!(lines[rd..]
            .iter()
            .take(40)
            .any(|l| l.contains("SYS_VM_RESET gen=1")));
    }

    /// (c) The honest PARTIAL: the release carrier never echoes
    /// `w14-done` on COM1, the gen-2 residual freeze is verbatim
    /// (last `[guest]` line `w21 d | serial_8250`, no
    /// `w14 done:` post-bound census, no terminal marker), and
    /// the instrument prints are provably reverted.
    #[test]
    fn partial_honest_and_probes_reverted() {
        let log = read_anchor(CARRIER_LOG);
        let com1 = com1_stream(&log);
        assert!(
            !com1.contains("w14-done"),
            "the dd echo observed on the fixed carrier"
        );
        let last_guest = com1_stream(&log);
        assert!(
            last_guest
                .trim_end()
                .ends_with("serial_8250          /dev/ttyS       4 64-95 serial"),
            "gen-2 freeze point drifted: {:?}",
            last_guest.lines().last()
        );
        assert!(
            !log.contains("exiting; teardown via SYS_PROCESS_EXIT"),
            "the harvested run printed a clean teardown"
        );
        for probe in [
            "w24 injchk",
            "w24 uart",
            "w24 aring",
            "w24 uring",
            "w24 lapic",
            "w24 hpet",
            "w24 park:",
            "w21 vecirq",
            "thr_fwd",
            "dllwr",
        ] {
            assert_eq!(
                line_hits(&log, probe).len(),
                0,
                "reverted probe instrument printed on the release carrier: {probe}"
            );
        }
        let leg = read_anchor(LEG_RS);
        for sym in [
            "w24_probe_state",
            "thr_fwd",
            "dll_wr",
            "injchk",
            "w24_due_last",
            "w24 aring",
            "w24 uring",
            "w24 lapic",
            "w24 hpet",
            "w24 uart",
        ] {
            assert!(
                !leg.contains(sym),
                "probe instrument still in committed linux_leg.rs: {sym}"
            );
        }
    }

    /// Refutation-3 support: the uart-consistency re-derivation
    /// -- `thr=13119` guest TX bytes reached the port,
    /// `dllwr=3` early-window only, `lcr=0x13` DLAB clear, the
    /// last IER arm `v=0x7` with zero uart writes after it, and
    /// `rx_delivered=583` -- consistent with the "silence was
    /// the foreground dd" claim.
    #[test]
    fn uart_silence_consistent_with_foreground_dd() {
        let log = read_anchor(PROBE_LOG);
        let uart = last_census(&log, "w24 uart ");
        assert_eq!(census_field_u64(uart, "thr"), Some(13_119));
        assert_eq!(census_field_u64(uart, "dllwr"), Some(3));
        assert!(uart.contains("lcr=0x13"), "lcr drifted: {uart}");
        let ier_writes = line_hits(&log, "w20 uwr off=1 ");
        let last_ier = *ier_writes.last().expect("no IER writes");
        let lines: Vec<&str> = log.lines().collect();
        assert!(lines[last_ier].contains("v=0x7"), "last IER arm drifted");
        assert!(ier_writes.iter().all(|&i| i <= last_ier), "impossible");
        // No uart write at all follows the last IER arm -- the
        // "no `0x5` drain cycle ever followed" claim holds.
        let after = line_hits(&log, "w20 uwr ")
            .into_iter()
            .filter(|&i| i > last_ier)
            .count();
        assert_eq!(after, 0, "a uart write followed the last IER arm");
        let park = last_census(&log, "w24 park:");
        assert_eq!(census_field_u64(park, "ier"), Some(7));
        assert_eq!(census_field_u64(park, "dlv"), Some(583));
    }

    /// Refutation-1/-2 support: the mechanism wiring and the
    /// kernel consume machinery the doc names are verbatim in
    /// the merged sources -- the `w24_reirq` repost (last
    /// `(addr,data)`, `ISR_QUEUE`-gated, stride 16, cap 8, four
    /// transports), the refusal `w15_inj_in_flight` mark, the
    /// exception-commit demote (`vector < 32 && staged >= 32`
    /// into `staged_inject_tail`), the 32-park aging demote, the
    /// `h >= 32 && fresh` rotation, and the tail-pop on an
    /// empty head.
    #[test]
    fn mechanism_and_kernel_machinery_verbatim() {
        let leg = read_anchor(LEG_RS);
        for needle in [
            "const W24_REIRQ_MAX: u64 = 8;",
            "const W24_REIRQ_STRIDE: u64 = 16;",
            "fn w24_reirq(",
            "last_inject: Option<(u64, u32)>",
            "c.last_inject = Some((addr, data));",
            "w15_inj_in_flight = true;",
            "w16_deferred += 1;",
        ] {
            assert!(leg.contains(needle), "linux_leg missing {needle}");
        }
        assert_eq!(
            leg.matches("w24_reirq(").count(),
            5,
            "w24_reirq must be defined once and called for all four \
             transports"
        );
        let vm = read_anchor(VM_RS);
        for needle in [
            "staged_inject_tail",
            "W17_TAIL_DUP",
            "W17_DEMOTE_DROP",
            "if vector < 32 && staged >= 32",
        ] {
            assert!(vm.contains(needle), "vm.rs missing {needle}");
        }
        let vmx = read_anchor(VMXRUN_RS);
        for needle in [
            "W17_STAGED_INJECT_MAX_PARK: u32 = 32",
            "staged_inject_tail",
            "W17_STARVE_DEMOTED",
        ] {
            assert!(vmx.contains(needle), "vmxrun.rs missing {needle}");
        }
    }

    /// (b) Regression legs: `w14 irq inject` fires on both
    /// generations, per-gen feeds re-armed, `w19 rngprobe end`
    /// ran twice -- and the gen-2 `w11 svc err` exists (the
    /// note finding below asserts the doc names it).
    #[test]
    fn regression_legs_activity_verbatim() {
        let log = read_anchor(CARRIER_LOG);
        let reset = *line_hits(&log, "SYS_VM_RESET gen=1")
            .first()
            .expect("gen-1 reset missing");
        let lines: Vec<&str> = log.lines().collect();
        let (g1, g2): (usize, usize) = (
            line_hits(&log, "w14 irq inject")
                .iter()
                .filter(|&&i| i < reset)
                .count(),
            line_hits(&log, "w14 irq inject")
                .iter()
                .filter(|&&i| i > reset)
                .count(),
        );
        assert!(g1 >= 30 && g2 >= 4, "irq inject gens drifted: {g1}/{g2}");
        assert!(log.contains("w24 door fed gen=1"));
        assert!(log.contains("w24 s17 fed gen=1"));
        assert_eq!(
            line_hits(&log, "w19 rngprobe end").len(),
            2,
            "rngprobe did not re-run on gen-2"
        );
        let present = line_hits(&log, "present: pci");
        assert_eq!(present.len(), 5, "present-line census drifted");
        assert!(
            present.iter().all(|&i| i < reset),
            "a present: line printed on gen-2"
        );
        assert!(
            lines[reset..].iter().any(|l| l.contains("w11 svc err")),
            "the gen-2 svc err is missing"
        );
    }

    /// Scope audit: the impl delta's only production byte is
    /// `vmm_smoke/src/linux_leg.rs` (zero kernel/src/shared/
    /// init/tools), and this review lane authors zero production
    /// bytes of its own.
    #[test]
    fn impl_scope_and_zero_rev_production_bytes() {
        let prod = diff_names(
            "ee44fefe5^1",
            "ee44fefe5",
            &["kernel/src", "shared", "init", "vmm_smoke/src", "tools"],
        );
        assert_eq!(
            prod,
            vec!["vmm_smoke/src/linux_leg.rs".to_string()],
            "impl production scope drifted: {prod:?}"
        );
        let rev = diff_names(
            "ee44fefe5",
            "9c90fa1157e8302398217c9ef5e2787ff1c75356",
            &["kernel/src", "shared", "init", "vmm_smoke/src", "tools"],
        );
        assert!(
            rev.is_empty(),
            "rev lane authored production bytes: {rev:?}"
        );
    }

    /// Rev-lane bookkeeping: review doc, evidence slices, source
    /// audit, suite-diff, sidecar, TRACK-U END row, lib.rs x3
    /// admits, .gitignore negation, US-ASCII authored bytes.
    #[test]
    fn rev_lane_bookkeeping() {
        for path in [
            REVIEW_DOC,
            "kernel/logs/rev-w24-post-exec-io/evidence-slices.log",
            "kernel/logs/rev-w24-post-exec-io/source-audit.log",
            "kernel/logs/rev-w24-post-exec-io/suite-failed-diff.txt",
            SIDECAR,
            LANE_DOC,
            LANE_SIDECAR,
            CARRIER_LOG,
            CARRIER_CMD,
            PROBE_LOG,
            PROBE_CMD,
            IMPL_PIN,
        ] {
            assert!(
                repo_root().join(path).exists(),
                "missing deliverable {path}"
            );
        }
        let lib = read_anchor(LIB_RS);
        assert!(lib.contains("\"r_rev_w24_post_exec_io\""));
        assert!(lib.contains("| w24-post-exec-io-rev |"));
        let tracker = read_anchor(TRACKER);
        assert!(tracker.contains("| w24-post-exec-io-rev |"));
        assert!(tracker.contains("| w24-post-exec-io |"));
        let gi = read_anchor(GITIGNORE);
        assert!(
            gi.contains("!kernel/logs/rev-w24-post-exec-io/"),
            ".gitignore missing rev log negation"
        );
        assert!(successor_admits("pub mod r_rev_w24_post_exec_io;"));
        assert!(successor_admits("| w24-post-exec-io-rev |"));
        assert!(read_anchor(SELF_RS).is_ascii(), "pin file US-ASCII");
        assert!(read_anchor(REVIEW_DOC).is_ascii(), "review doc US-ASCII");
        assert!(read_anchor(SIDECAR).is_ascii(), "rev sidecar US-ASCII");
    }

    // --- B. defect pins: assert the FIXED state, expected-red
    //        until a corr lane heals the impl surfaces ---

    /// F-W24PEI-REV-1 (m): "exactly 41 counted exits -- every
    /// single one reason=0x0 ... demand-fault storm at
    /// advancing userspace rips" is falsified on the committed
    /// carrier: the window carries 42 `reason=0x0` exits, 41
    /// at userspace rips plus one CPL0 #PF at
    /// `0xffffffff822ac270` (err=0x2). FIXED: the doc and the
    /// TRACK-U row name the real count and the kernel-rip exit.
    #[test]
    fn defect_m_w24pei_rev1_exit_count_off_by_one() {
        // Carrier re-anchor (stays green): the window census.
        let log = read_anchor(PROBE_LOG);
        let commit = *line_hits(&log, "w10 inject vec=0x25 exits=60025 ok=1")
            .last()
            .expect("the 0x25 commit print missing");
        let hlt = line_hits(&log, "VM-exit reason=0xc")
            .into_iter()
            .filter(|&i| log.lines().nth(i).unwrap_or("").contains("822b56ce"))
            .last()
            .expect("the parking hlt missing");
        let storms: Vec<&str> = log
            .lines()
            .skip(commit + 1)
            .take(hlt - commit - 1)
            .filter(|l| l.contains("VM-exit reason=0x0"))
            .collect();
        assert_eq!(storms.len(), 42, "storm-exit census drifted");
        assert!(
            storms.iter().any(|l| l.contains("rip=0xffffffff822ac270")),
            "the kernel-rip exit went missing"
        );
        // FIXED surfaces: both docs stop claiming "exactly 41"
        // and name the kernel-rip exit.
        let doc = read_anchor(LANE_DOC);
        assert!(
            !doc.contains("exactly 41"),
            "lane doc still claims exactly 41 counted exits -- \
             the carrier carries 42 (41 user rips + the \
             kernel-rip #PF at 0xffffffff822ac270)"
        );
        assert!(
            doc.contains("0xffffffff822ac270")
                || doc.contains("kernel rip")
                || doc.contains("kernel-rip"),
            "lane doc does not name the kernel-rip exit"
        );
        let tracker = read_anchor(TRACKER);
        let row = tracku_row(&tracker, "| w24-post-exec-io |");
        assert!(
            !row.contains("exactly 41"),
            "TRACK-U row still claims exactly 41 exits"
        );
    }

    /// F-W24PEI-REV-2 (m): "32 `w24 reirq` prints (8 rounds x
    /// blk/net/rng/con) inside the canonical bound's own exit
    /// window" and "con `v=0x22` x8" are falsified on the
    /// committed carrier: 29 reposts sit inside the bound park
    /// and 3 in an earlier pre-conprobe park; con reposted
    /// `v=0x21` once + `v=0x22` seven times. FIXED: doc and
    /// TRACK-U name the true census.
    #[test]
    fn defect_m_w24pei_rev2_reirq_window_and_con_vector() {
        // Carrier re-anchor (stays green): the census split.
        let log = read_anchor(CARRIER_LOG);
        let reirq = line_hits(&log, "w24 reirq");
        assert_eq!(reirq.len(), 32, "reirq census drifted");
        let conprobe = *line_hits(&log, "w21 conprobe done")
            .first()
            .expect("conprobe done missing");
        let early = reirq.iter().filter(|&&i| i < conprobe).count();
        assert_eq!(early, 3, "early-park repost census drifted");
        let lines: Vec<&str> = log.lines().collect();
        let con21 = reirq
            .iter()
            .filter(|&&i| lines[i].contains("con") && lines[i].contains("v=0x21"))
            .count();
        let con22 = reirq
            .iter()
            .filter(|&&i| lines[i].contains("con") && lines[i].contains("v=0x22"))
            .count();
        assert_eq!((con21, con22), (1, 7), "con vector census drifted");
        // FIXED surfaces: the bound-window claim and the x8
        // con-vector claim are corrected (naming the 0x21
        // repost or dropping the falsified framing).
        let doc = read_anchor(LANE_DOC);
        assert!(
            doc.contains("v=0x21") || !doc.contains("inside the canonical bound"),
            "lane doc still ties all 32 reposts to the bound \
             window and con v=0x22 x8 -- con reposted v=0x21 x1 \
             + v=0x22 x7, and 3 reposts fired in an early park"
        );
        let tracker = read_anchor(TRACKER);
        let row = tracku_row(&tracker, "| w24-post-exec-io |");
        assert!(
            !row.contains("fired inside the canonical bound window"),
            "TRACK-U row still claims 32 prints inside the bound window"
        );
    }

    /// F-W24PEI-REV-3 (m): "On the BROKEN probe/canonical runs
    /// the `cf9rst` exec line arrived byte-garbled" is falsified
    /// on the committed probe carrier: NO cf9 exec line arrived
    /// at all -- zero `cf9rst`/`w21ctf9`/`can't access` hits
    /// (the garbled remnant is release-carrier-only, line
    /// 344689). The dead-park froze the pipeline before the
    /// script's door exec was ever emitted. FIXED: the doc names
    /// that the exec never arrived on the broken run.
    #[test]
    fn defect_m_w24pei_rev3_probe_run_garble_never_arrived() {
        // Carrier re-anchor (stays green): the probe carrier
        // carries no cf9 exec line; the release carrier carries
        // the garbled remnant.
        let probe = read_anchor(PROBE_LOG);
        for needle in ["cf9rst", "w21ctf9", "can't access", "w21rst door"] {
            assert_eq!(
                line_hits(&probe, needle).len(),
                0,
                "probe carrier carries a cf9 exec line: {needle}"
            );
        }
        let release = read_anchor(CARRIER_LOG);
        assert!(
            release.contains("can't access w21ctf9"),
            "the release-carrier garbled remnant went missing"
        );
        // FIXED surface: the doc no longer attributes a garbled
        // arrival to the broken runs (or names the non-arrival).
        let doc = read_anchor(LANE_DOC);
        assert!(
            doc.contains("never arrived") || !doc.contains("arrived byte-garbled"),
            "lane doc still claims the cf9rst exec line arrived \
             byte-garbled on the broken probe/canonical runs -- \
             the probe carrier carries no exec line at all"
        );
    }

    /// F-W24PEI-REV-4 (m): TRACK-U "`w21 conprobe done` x2" is
    /// falsified on the committed release carrier: the marker
    /// prints exactly once (gen-1, line 339353) -- gen-2 froze
    /// mid-dump before printing it. FIXED: the row names x1 /
    /// gen-1-only.
    #[test]
    fn defect_m_w24pei_rev4_conprobe_done_x1() {
        // Carrier re-anchor (stays green): exactly one print.
        let log = read_anchor(CARRIER_LOG);
        assert_eq!(
            line_hits(&log, "w21 conprobe done").len(),
            1,
            "conprobe-done census drifted"
        );
        let tracker = read_anchor(TRACKER);
        let row = tracku_row(&tracker, "| w24-post-exec-io |");
        assert!(
            !row.contains("conprobe done` x2"),
            "TRACK-U row still claims conprobe done x2 -- the \
             carrier carries it once (gen-1; gen-2 froze mid-dump)"
        );
    }

    /// F-W24PEI-REV-5 (n): the "Block i/o kept retiring across
    /// the reset" narration elides the one errored gen-2 queue
    /// submission -- `w11 svc err` at release 344751, the first
    /// svc attempt after the gen-1 reset commit. FIXED: the doc
    /// names the errored submission.
    #[test]
    fn defect_n_w24pei_rev5_gen2_svc_err_unnamed() {
        let log = read_anchor(CARRIER_LOG);
        let reset = *line_hits(&log, "SYS_VM_RESET gen=1")
            .first()
            .expect("gen-1 reset missing");
        let errs = line_hits(&log, "w11 svc err");
        assert_eq!(errs.len(), 1, "svc err census drifted");
        assert!(errs[0] > reset, "svc err is not gen-2");
        let doc = read_anchor(LANE_DOC);
        assert!(
            doc.contains("svc err"),
            "lane doc still elides the gen-2 `w11 svc err` \
             submission (release 344751, right after the reset)"
        );
    }

    /// F-W24PEI-REV-6 (n): "Device enumeration intact on both
    /// gens" cites `present:` lines that exist only on gen-1
    /// (all five at 12594-12598; zero on gen-2 -- gen-2's
    /// intactness is activity-evidenced by the irq injects +
    /// svc traffic, not line-evidenced). FIXED: the doc scopes
    /// the cited evidence.
    #[test]
    fn defect_n_w24pei_rev6_present_lines_gen1_only() {
        let log = read_anchor(CARRIER_LOG);
        let reset = *line_hits(&log, "SYS_VM_RESET gen=1")
            .first()
            .expect("gen-1 reset missing");
        let present = line_hits(&log, "present: pci");
        assert_eq!(present.len(), 5, "present-line census drifted");
        assert!(
            present.iter().all(|&i| i < reset),
            "a present: line printed on gen-2"
        );
        let doc = read_anchor(LANE_DOC);
        assert!(
            !doc.contains("intact on both gens")
                || doc.contains("gen-1 only")
                || doc.contains("gen-2 activity"),
            "lane doc still cites the gen-1-only `present:` lines \
             as both-gens enumeration evidence"
        );
    }
}
