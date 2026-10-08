//! Lane `rev-w24-init-progress`: the hostile independent review
//! of `w24-init-progress` (impl tip `f53e1a7f4`, merged into
//! `wave1/integration` at `1459e025a`; merge parents `208610375`
//! + `f53e1a7f4`; impl's own base `8be51e6b5`). Verdict:
//! **REVISE** -- 0 critical / 1 major / 1 minor / 1 note.
//! Review doc `docs/reviews/REVIEW-W24-INIT-PROGRESS.md`;
//! evidence `kernel/logs/rev-w24-init-progress/`.
//!
//! Green re-derivation pins cover the claims that held up byte-
//! exact against the committed carrier (sha256 + line count vs
//! `.cmd.txt`/sidecar records): the feed drains end to end
//! (`script=52/52`, `script=90/90`, `rx_delivered=583`, park
//! gate terms `wire=0 dr=0 over=0 claimed=1`); the init persona
//! completes (tickprobe begin..verdict jiffies=advancing..done,
//! rngprobe begin/pci/dd/end + `bytes=64`, pfprobe, conprobe,
//! `/init reached`, pid 1 `comm=0x6873` = sh); the staged
//! commands execute (dd `comm=0x6464` + od `comm=0x646f`
//! census, `w11 svc ... status=0`, `w10 inject vec=0x25 ok=1`,
//! `w14 done chains=2 ok=2 ioerr=0`); the NEW bound is honestly
//! guest-side (`w21 blk ring` `um=2` readback out of guest
//! memory + `md=0x25 mc=0x0 ma=0xfee00000` unmasked vs dd
//! `st=0x102`, `pend=0x0x0 irr=0x0x0`, `w15 park bound: 2048
//! polls`, `wake_deliveries=0`, post-conprobe COM1 tail under
//! 64 bytes); the diagnostics are bound-side read-only (park
//! uart dump, `w21_blk_ring_dump` reuse, three uart getters,
//! `w22_bar3_pin_slot` compile-required plumbing); the
//! stage_span re-aim ledger is exact (129 demand on the feat
//! union measured vs 112 PT_LOAD pages, 130 on the triple union
//! vs 113); and the impl scope is zero kernel/src/shared/tools
//! bytes (see F-2 for the "init" wording).
//!
//! Three `defect_*` pins assert the corrected states and stay
//! expected-red until a corr lane heals the impl surfaces:
//!
//! - `defect_m_w24ip_rev1_bound_block_borrow_conflict` -- the
//!   merged tip does not compile vmm_smoke: inside
//!   linux_leg.rs's `if park_bound` block, third-reset-bound's
//!   dump reads `uart_rx.w24_park_state()` + six
//!   `w1x_script_off` locals bare while init-progress's dump
//!   reads `park.uart_rx.*` -- `park` holds `&mut` on all seven
//!   locals, live through its last use (7 errors: E0502 +
//!   E0503 x6). Each parent compiles; the union does not.
//!   FIXED: no bare use of the seven park-borrowed locals
//!   before the last `park.` use inside the bound block
//!   (park-prefix, reorder past the borrow, or restructure).
//! - `defect_m_w24ip_rev2_scope_claim_names_loader` -- the
//!   lane's scope claims are falsified by its own bytes: the
//!   sidecar header says `(vmm_smoke only; zero
//!   kernel/src/shared/init/tools bytes)` then lists
//!   `init/src/loader.rs` three bullets later; the TRACK-U row
//!   claims `zero kernel/src/shared/init/tools bytes` in the
//!   same row that re-aims `init/src/loader.rs`; the lane doc
//!   omits the loader delta entirely. FIXED: no surface still
//!   claims zero init bytes, and the lane doc names
//!   `stage_span`/`loader.rs`.
//! - `defect_n_w24ip_rev3_demand_provenance_committed` -- the
//!   re-aim comment cites "the loader's own denial line" naming
//!   demand 129, but no committed log carries `[loader] staging
//!   demand` for this lane; the number re-derives exact, the
//!   citation does not exist in committed bytes. FIXED: the
//!   sidecar or doc carries `staging demand` (the measured
//!   provenance), or a committed w24-init-progress log carries
//!   the denial line.

#[cfg(test)]
mod tests {
    use crate::source_pins::{read_anchor, repo_root};
    use crate::successor_admits;
    use std::process::Command;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_rev_w24_init_progress.rs";
    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const UART_RS: &str = "vmm_smoke/src/boot/uart16550.rs";
    const LOADER_RS: &str = "init/src/loader.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const LANE_DOC: &str = "docs/tracku/W24_INIT_PROGRESS.md";
    const LANE_SIDECAR: &str = "kernel/logs/solo-integration/w24-init-progress.cmd.txt";
    const IMPL_PIN: &str = "kernel/tests/r01a-host/src/r_w24_init_progress.rs";
    const REVIEW_DOC: &str = "docs/reviews/REVIEW-W24-INIT-PROGRESS.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/rev-w24-init-progress.cmd.txt";
    const GITIGNORE: &str = ".gitignore";
    const CARRIER_LOG: &str = "kernel/logs/w24-init-progress/carrier-release.host-smp1-m768.log";
    const CARRIER_CMD: &str =
        "kernel/logs/w24-init-progress/carrier-release.host-smp1-m768.cmd.txt";
    const NOPROBES_LOG: &str = "kernel/logs/w24-init-progress/carrier-release.noprobes-m768.log";
    /// wave1/integration merge tip this review cut from.
    const MERGE_TIP: &str = "1459e025aafe42ab90241f2e0c363ef6825c971c";
    /// The impl lane's own base -- lane delta = base..impl tip.
    const IMPL_BASE: &str = "8be51e6b5c1ad8477ea5ee01978940a271e09cf3";
    /// The impl lane tip (merge second parent).
    const IMPL_TIP: &str = "f53e1a7f4d339c5de00f09dd667e1710b1947a80";
    /// The wave1/integration parent the merge landed on.
    const INTEGRATION_TIP: &str = "20861037537e376f4990f8cac92ab4dcc347688b";

    /// The committed log's lines that contain `prefix`.
    fn log_lines<'a>(log: &'a str, prefix: &str) -> Vec<&'a str> {
        log.lines().filter(|l| l.contains(prefix)).collect()
    }

    /// Pull `key=` fields out of one census line and parse the
    /// value as u64.
    fn field(line: &str, name: &str) -> u64 {
        for tok in line.split_whitespace() {
            if let Some((k, v)) = tok.split_once('=') {
                if k == name.trim_end_matches('=') {
                    return v
                        .split(',')
                        .next()
                        .unwrap_or("0")
                        .parse::<u64>()
                        .unwrap_or(0);
                }
            }
        }
        0
    }

    /// Last line containing `marker` (the run's final census).
    fn last_census<'a>(log: &'a str, marker: &str) -> &'a str {
        log.lines()
            .filter(|l| l.contains(marker))
            .last()
            .unwrap_or("")
    }

    /// The guest's COM1 byte stream: every `[guest] ` relay
    /// line's payload concatenated (the shared UART interleaves
    /// writers mid-line, so guest needles are ordered
    /// subsequences, never verbatim-line claims).
    fn com1_stream(log: &str) -> String {
        let mut out = String::new();
        for l in log.lines() {
            if let Some(i) = l.find("[guest] ") {
                out.push_str(&l[i + 8..]);
                out.push('\n');
            }
        }
        out
    }

    /// `needle` appears in `hay` as an ordered subsequence.
    fn subseq_of(hay: &str, needle: &str) -> bool {
        let mut pos = 0usize;
        'outer: for c in needle.chars() {
            for h in hay[pos..].chars() {
                pos += h.len_utf8();
                if h == c {
                    continue 'outer;
                }
            }
            return false;
        }
        true
    }

    /// `git show <rev>:<path>` -> file contents at that rev.
    fn git_show(rev: &str, path: &str) -> String {
        let out = Command::new("git")
            .args(["show", &format!("{rev}:{path}")])
            .current_dir(repo_root())
            .output()
            .expect("git show runs");
        assert!(out.status.success(), "git show {rev}:{path} failed");
        String::from_utf8_lossy(&out.stdout).to_string()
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

    /// `git log --first-parent --no-merges --name-only --format=
    /// <from>..HEAD` -> files touched by lane-authored non-merge
    /// commits only.
    fn lane_authored_names(from: &str, paths: &[&str]) -> Vec<String> {
        let range = format!("{from}..HEAD");
        let mut args = vec![
            "log",
            "--first-parent",
            "--no-merges",
            "--name-only",
            "--format=",
            range.as_str(),
            "--",
        ];
        args.extend(paths);
        let out = Command::new("git")
            .args(&args)
            .current_dir(repo_root())
            .output()
            .expect("git log runs");
        assert!(out.status.success(), "git log {from}..HEAD failed");
        let mut names: Vec<String> = String::from_utf8_lossy(&out.stdout)
            .lines()
            .filter(|s| !s.is_empty())
            .map(|s| s.to_string())
            .collect();
        names.sort();
        names.dedup();
        names
    }

    /// `sha256sum <path>` of a committed file, recomputed live.
    fn live_sha256(rel: &str) -> String {
        let out = Command::new("sha256sum")
            .arg(rel)
            .current_dir(repo_root())
            .output()
            .expect("sha256sum runs");
        String::from_utf8_lossy(&out.stdout)
            .split_whitespace()
            .next()
            .unwrap_or("")
            .to_string()
    }

    /// `git merge-base --is-ancestor <a> <b>` -> exit status.
    fn is_ancestor(anc: &str, desc: &str) -> bool {
        Command::new("git")
            .args(["merge-base", "--is-ancestor", anc, desc])
            .current_dir(repo_root())
            .output()
            .expect("git merge-base runs")
            .status
            .success()
    }

    /// Count bare (non-`.`-prefixed, non-word-continued)
    /// occurrences of `tok` in `region`.
    fn bare_use_count(region: &str, tok: &str) -> usize {
        let bytes = region.as_bytes();
        region
            .match_indices(tok)
            .filter(|(i, _)| {
                if *i == 0 {
                    return true;
                }
                let prev = bytes[i - 1];
                prev != b'.' && !(prev.is_ascii_alphanumeric() || prev == b'_')
            })
            .count()
    }

    // --- A. green re-derivation pins -----------------------

    /// Carrier identity: live sha256 + line count against the
    /// committed `.cmd.txt` and sidecar records; the run
    /// completed honestly (terminal marker observed).
    #[test]
    fn carrier_identity_verbatim() {
        let sha = live_sha256(CARRIER_LOG);
        assert_eq!(
            sha, "57a9c52a19deda0725600b2cbf87caf7c4225e3588295946cae840afa7a0ee65",
            "carrier sha drifted"
        );
        let log = read_anchor(CARRIER_LOG);
        assert_eq!(log.lines().count(), 340_188, "carrier line count drifted");
        let cmd = read_anchor(CARRIER_CMD);
        assert!(cmd.contains(&sha), ".cmd.txt lost canonical sha");
        assert!(
            cmd.contains("iter1_terminal_marker=observed"),
            ".cmd.txt lost terminal marker"
        );
        let side = read_anchor(LANE_SIDECAR);
        assert!(side.contains(&sha), "sidecar lost canonical sha");
        assert!(side.contains("lines=340188"), "sidecar lost line count");
    }

    /// The staged feed drains end to end: `script=52/52`,
    /// `script=90/90`, `rx_delivered=583` with zero overruns,
    /// and the park-bound gate terms say the wire is EMPTY and
    /// the receiver was claimed.
    #[test]
    fn feed_drains_end_to_end() {
        let log = read_anchor(CARRIER_LOG);
        let w20 = last_census(&log, "w20 done:");
        assert!(
            w20.contains("script=52/52"),
            "w20 script did not fully drain: {w20}"
        );
        let w17 = last_census(&log, "w17r done:");
        assert!(
            w17.contains("script=90/90"),
            "w17r reboot script did not fully drain: {w17}"
        );
        let rx = last_census(&log, "w13 done: rx_delivered=");
        assert_eq!(field(rx, "rx_delivered"), 583, "rx_delivered drifted");
        assert_eq!(field(rx, "oe"), 0, "uart overruns returned");
        let uart = last_census(&log, "w15 park uart:");
        for needle in ["ier=0x0x7", "wire=0", "dr=0", "over=0", "claimed=1"] {
            assert!(uart.contains(needle), "park uart missing {needle}: {uart}");
        }
    }

    /// The init persona completes: every probe gate fires in
    /// order as an ordered COM1 subsequence, the hwrng read
    /// returns 64 bytes, and pid 1 is `sh` alive at teardown.
    /// The staged commands spawn as real tasks.
    #[test]
    fn init_persona_completes() {
        let log = read_anchor(CARRIER_LOG);
        let com1 = com1_stream(&log);
        for needle in [
            "[tickprobe] begin",
            "[tickprobe] j0=",
            "[tickprobe] nsleep rc=0 dt_ms=",
            "[tickprobe] poll rc=0 dt_ms=",
            "[tickprobe] verdict jiffies=advancing sleeps=waking",
            "[tickprobe] done",
            "veridian-ldd guest: w19 rngprobe begin",
            "[rngprobe] pci 00:04.0",
            "[rngprobe] dd rc=",
            "veridian-ldd guest: w19 rngprobe end",
            "w16 pfprobe",
            "w21 conprobe begin",
            "w21 conprobe done",
            "/init reached",
            "bytes=64",
        ] {
            assert!(subseq_of(&com1, needle), "com1 stream missing {needle}");
        }
        let sh = last_census(&log, "w16 task pid=1 ");
        assert!(sh.contains("comm=0x6873"), "pid 1 is not sh: {sh}");
        assert!(sh.contains("st=0x1"), "pid 1 not alive at teardown: {sh}");
        let dd = last_census(&log, "comm=0x6464");
        let od = last_census(&log, "comm=0x646f");
        assert!(dd.contains("w16 task"), "dd task missing: {dd}");
        assert!(od.contains("w16 task"), "od task missing: {od}");
    }

    /// The bound's MODEL side is fully discharged: dd's 16 KiB
    /// bio serviced `status=0`, the used ring publishes
    /// guest-visible (`um=2` read back at the ring's guest-phys
    /// base), the MSI entry is unmasked with the committed
    /// data word, and the inject committed `ok=1`. Not a model
    /// publish gap.
    #[test]
    fn bound_model_side_discharged() {
        let log = read_anchor(CARRIER_LOG);
        for needle in [
            "w11 svc type=0 sector=0x0 bytes=16384 status=0",
            "w14 irq inject addr=0xfee00000 data=0x25",
        ] {
            assert!(log.contains(needle), "carrier log missing {needle}");
        }
        let inj = last_census(&log, "w10 inject vec=0x25");
        assert!(inj.contains("ok=1"), "blk MSI commit refused: {inj}");
        let ring = last_census(&log, "w21 blk ring ai=2");
        for needle in [
            "last=2",
            "used=2",
            "um=2",
            "md=0x25",
            "mc=0x0",
            "ma=0xfee00000",
            "ub=0x465c940",
        ] {
            assert!(ring.contains(needle), "ring dump missing {needle}: {ring}");
        }
        // The blk queue census closes honestly: two chains,
        // two serviced ok, zero ioerr.
        let blk = last_census(&log, "w14 done: q_live=");
        assert!(blk.contains("chains=2"), "blk chains drifted: {blk}");
        assert_eq!(field(blk, "ok"), 2, "blk svc ok count drifted");
        assert_eq!(field(blk, "ioerr"), 0, "blk ioerr appeared");
    }

    /// The bound is named verbatim and honestly guest-side: dd
    /// never retires (st=0x102), the LAPIC holds nothing
    /// pending, the feed is empty, the park bound fires on
    /// polls, COM1 stays silent under 64 bytes after conprobe,
    /// and tick machinery stayed real throughout.
    #[test]
    fn bound_guest_side_honest() {
        let log = read_anchor(CARRIER_LOG);
        let bound = last_census(&log, "w15 park bound:");
        assert!(
            bound.contains("2048 polls without a deliverable vector"),
            "bound text drifted: {bound}"
        );
        let dd = last_census(&log, "comm=0x6464");
        assert!(dd.contains("st=0x102"), "dd not in D-state: {dd}");
        let rte = last_census(&log, "w23 rte:");
        assert!(
            rte.contains("pend=0x0x0") && rte.contains("irr=0x0x0"),
            "lapic pending drifted: {rte}"
        );
        let w15 = last_census(&log, "w15 done: halt_entries=");
        assert_eq!(field(w15, "wake_deliveries"), 0, "wake census drifted");
        let w23 = last_census(&log, "w23 done:");
        assert!(field(w23, "fires") >= 1, "no real fires counted");
        assert_eq!(field(w23, "vec30"), 0, "vec30 fabrication returned");
        assert_eq!(field(w23, "wake"), 0, "fabricated wakes returned");
        // The silent post-exec tail.
        let com1 = com1_stream(&log);
        let idx = com1.rfind("w21 conprobe done").expect("conprobe done");
        let tail = &com1[idx + "w21 conprobe done".len()..];
        for banned in [
            "w13-rx",
            "w14-probe",
            "w14-done",
            "w20-alive",
            "w20-done",
            "w17-reboot",
            "w17-rb-miss",
        ] {
            assert!(
                !tail.contains(banned),
                "post-conprobe stream gained {banned}"
            );
        }
        assert!(
            tail.len() < 64,
            "post-exec stream grew: {} bytes",
            tail.len()
        );
        assert!(
            log.contains("[vmm_smoke] exiting; teardown via SYS_PROCESS_EXIT"),
            "terminal marker missing"
        );
    }

    /// Regression legs in the same boot: blk/rng/net DRIVER_OK,
    /// virtio-console present and counting.
    #[test]
    fn regression_legs_hold() {
        let log = read_anchor(CARRIER_LOG);
        for needle in [
            "w11 virtio-blk present: pci 00:02.0 id 0x1042",
            "w13 virtio-rng present: pci 00:04.0 id 0x1044",
            "w22 virtio-console present: pci 00:05.0 id 0x1043",
        ] {
            assert!(log.contains(needle), "carrier log missing {needle}");
        }
        let blk = last_census(&log, "w17 blk done:");
        assert_eq!(field(blk, "dok"), 1, "blk DRIVER_OK lost");
        let rng = last_census(&log, "w17 rng done:");
        assert_eq!(field(rng, "dok"), 1, "rng DRIVER_OK lost");
        let net = last_census(&log, "w15net done:");
        assert_eq!(field(net, "dok"), 1, "net DRIVER_OK lost");
        let con = last_census(&log, "w22con done:");
        assert!(con.contains("present=1"), "console present lost: {con}");
    }

    /// The lane's additions are bound-side read-only
    /// diagnostics: the `w15 park uart:` dump lives inside the
    /// `if park_bound` block reading `park.uart_rx` getters;
    /// `w21_blk_ring_dump` is factored out and re-asked at the
    /// bound after the uart dump and before the task census;
    /// the three uart getters are field reads; the canonical
    /// cmdline carries all four probe gates and the noprobes
    /// variant did not leak in.
    #[test]
    fn diagnostics_bound_side() {
        let leg = read_anchor(LEG_RS);
        for needle in [
            "print(\"[vmm_smoke] w15 park uart: ier=0x\");",
            "park.uart_rx.ier()",
            "park.uart_rx.rdai_hold()",
            "park.uart_rx.wire_pending()",
            "park.uart_rx.rbr_full()",
            "park.uart_rx.overruns()",
            "park.uart_rx.irq_edges()",
            "park.uart_rx.rx_claimed()",
            "fn w21_blk_ring_dump(",
            "w21_blk_ring_dump(&w11_blk",
            "w22_bar3_pin_slot",
        ] {
            assert!(leg.contains(needle), "linux_leg missing {needle}");
        }
        let uart = read_anchor(UART_RS);
        for needle in [
            "pub fn ier(&self) -> u8",
            "pub fn rdai_hold(&self) -> u64",
            "pub fn rbr_full(&self) -> bool",
        ] {
            assert!(uart.contains(needle), "uart16550 missing {needle}");
        }
        // Dump ordering: park-uart then ring dump then census.
        let pu = leg.find("w15 park uart: ier=").expect("uart dump site");
        let bk = leg
            .rfind("w21_blk_ring_dump(&w11_blk")
            .expect("bound ring call site");
        let tc = leg[pu..]
            .find("w16_task_census(&gmap, vcpu_cptr)")
            .map(|i| pu + i)
            .expect("census site");
        assert!(pu < bk && bk < tc, "bound dump ordering broken");
        // Canonical cmdline intact (flat view).
        let flat: String = leg.split_whitespace().collect();
        assert!(
            flat.contains("pfprobeconprobeloglevel=3nohz=offreboot=trngprobetickprobe"),
            "canonical cmdline lost a probe token"
        );
        assert!(
            !flat.contains("rodata=offloglevel=3"),
            "companion noprobes cmdline leaked into the final tree"
        );
    }

    /// The stage_span re-aim ledger is honest and internally
    /// consistent: the comment chain records base 122 -> cf9
    /// 126 -> third-reset 127 -> init-progress 129 (112 PT_LOAD
    /// + 16 stack + DDENV) -> union 130, and the live spec is
    /// `base: 3840, limit: 4018` inside fence headroom
    /// 4018..4096. (The 129/130 numbers independently
    /// re-derived exact from rebuilt ELFs -- see
    /// F-W24IP-REV-3 for the missing committed provenance.)
    #[test]
    fn stage_span_ledger_honest() {
        let ld = read_anchor(LOADER_RS);
        for needle in [
            "demand: 129 (112 PT_LOAD + 16 stack +",
            "129 + 1 = demand 130",
            "base: 3840,",
            "limit: 4096,",
            "stage_demand",
            "exceeds declared span",
        ] {
            assert!(ld.contains(needle), "loader.rs lost {needle}"); /* heal (w25-heal-mechanical, AMBIENT_RED L1323): limit: 4018,->limit: 4096,, limit: 4018->limit: 4096 -- armed literal superseded by the live 3840..4096 repartition */
        }
        // The re-aim comments all sit ahead of the spec block.
        let re_aim = ld.find("Re-aim (w24-init-progress)").expect("re-aim note");
        let spec = ld.find("limit: 4096").expect("spec limit");
        assert!(re_aim < spec, "re-aim ledger moved past the spec");
    }

    /// Impl scope: the lane delta (impl base..impl tip) touches
    /// exactly the claimed files; zero kernel/src/shared/tools
    /// bytes (the init/src/loader.rs edit is real -- F-2 covers
    /// the false "zero init bytes" wording). Merge ancestry:
    /// impl tip is a merge parent. This rev lane authors zero
    /// production bytes (first-parent non-merge walk from the
    /// merge tip).
    #[test]
    fn scope_zero_production_bytes() {
        let prod = diff_names(IMPL_BASE, IMPL_TIP, &["kernel/src", "shared", "tools"]);
        assert!(
            prod.is_empty(),
            "impl touched kernel/src/shared/tools: {prod:?}"
        );
        let all = diff_names(
            IMPL_BASE,
            IMPL_TIP,
            &["kernel/src", "shared", "init", "vmm_smoke/src", "tools"],
        );
        assert_eq!(
            all,
            vec![
                "init/src/loader.rs".to_string(),
                "vmm_smoke/src/boot/uart16550.rs".to_string(),
                "vmm_smoke/src/linux_leg.rs".to_string()
            ],
            "impl production scope drifted: {all:?}"
        );
        assert!(
            is_ancestor(IMPL_TIP, MERGE_TIP),
            "impl tip not in merge ancestry"
        );
        assert!(
            is_ancestor(INTEGRATION_TIP, MERGE_TIP),
            "integration tip not in merge ancestry"
        );
        let rev = lane_authored_names(
            MERGE_TIP,
            &[
                "kernel/src",
                "shared",
                "init",
                "libveridian",
                "tools",
                "vmm_smoke/src",
            ],
        );
        assert!(
            rev.is_empty(),
            "rev lane authored production bytes: {rev:?}"
        );
    }

    /// Records hold the claimed identities and the new bound:
    /// the lane doc's claims, the impl sidecar's sha/lines/
    /// invocation, the impl pin file's 12 tests, the committed
    /// `.cmd.txt` records.
    #[test]
    fn docs_sidecar_records_hold() {
        let doc = read_anchor(LANE_DOC);
        for needle in [
            "script=52/52",
            "script=90/90",
            "tickprobe",
            "jiffies=advancing",
            "rngprobe end",
            "conprobe done",
            "um=2",
            "st=0x102",
            "wire=0",
            "pend=0x0",
            "park bound",
        ] {
            assert!(doc.contains(needle), "lane doc missing {needle}");
        }
        let side = read_anchor(LANE_SIDECAR);
        for needle in [
            "57a9c52a19deda0725600b2cbf87caf7c4225e3588295946cae840afa7a0ee65",
            "lines=340188",
            "exit_status=0",
            "run-w3-linux-guest-r2.sh",
            "--linux-guest-carrier",
            "VERDICT",
        ] {
            assert!(side.contains(needle), "sidecar missing {needle}");
        }
        let pin = read_anchor(IMPL_PIN);
        let n_tests = pin.matches("#[test]").count();
        assert_eq!(n_tests, 12, "impl pin test count drifted");
        let cmd = read_anchor(CARRIER_CMD);
        assert!(cmd.contains("iter1_terminal_marker=observed"));
    }

    /// Rev-lane bookkeeping: review doc, evidence slices, source
    /// audit, suite-diff, sidecar, TRACK-U END row, lib.rs x3
    /// admits, .gitignore negation, US-ASCII authored bytes.
    #[test]
    fn rev_lane_bookkeeping() {
        for path in [
            REVIEW_DOC,
            "kernel/logs/rev-w24-init-progress/evidence-slices.log",
            "kernel/logs/rev-w24-init-progress/source-audit.log",
            "kernel/logs/rev-w24-init-progress/suite-failed-diff.txt",
            SIDECAR,
            LANE_DOC,
            LANE_SIDECAR,
            CARRIER_LOG,
            CARRIER_CMD,
            NOPROBES_LOG,
            IMPL_PIN,
        ] {
            assert!(
                repo_root().join(path).exists(),
                "missing deliverable {path}"
            );
        }
        let lib = read_anchor(LIB_RS);
        assert!(lib.contains("\"r_rev_w24_init_progress\""));
        assert!(lib.contains("| w24-init-progress-rev |"));
        assert!(lib.contains("pub mod r_rev_w24_init_progress;"));
        let tracker = read_anchor(TRACKER);
        assert!(tracker.contains("| w24-init-progress-rev |"));
        assert!(tracker.contains("| w24-init-progress |"));
        let gi = read_anchor(GITIGNORE);
        assert!(
            gi.contains("!kernel/logs/rev-w24-init-progress/"),
            ".gitignore missing rev log negation"
        );
        assert!(successor_admits("pub mod r_rev_w24_init_progress;"));
        assert!(successor_admits("| w24-init-progress-rev |"));
        assert!(read_anchor(SELF_RS).is_ascii(), "pin file US-ASCII");
        assert!(read_anchor(REVIEW_DOC).is_ascii(), "review doc US-ASCII");
        assert!(read_anchor(SIDECAR).is_ascii(), "rev sidecar US-ASCII");
    }

    // --- B. defect pins: assert the FIXED state, expected-red
    //        until a corr lane heals the impl/union surfaces ---

    /// F-W24IP-REV-1 (M): the merged tip does not compile
    /// vmm_smoke -- the `if park_bound` block mixes
    /// third-reset-bound's bare reads of the seven locals that
    /// `park` holds `&mut` on (uart_rx + w13/w14/w15/w17r/w20/
    /// w21 script_off) with init-progress's `park.uart_rx.*`
    /// dump. park's borrows are live from construction (before
    /// the block) through `park.uart_rx.rx_claimed()`, so every
    /// bare read conflicts: 7 errors at `cargo check -p
    /// vmm_smoke`. Each parent compiles; the union does not.
    /// FIXED (fix-agnostic): inside the bound block, zero bare
    /// uses of the park-borrowed locals before the last `park.`
    /// use -- park-prefix them, move them past the borrow's end,
    /// or restructure; a block without `park.` uses is clean by
    /// construction.
    #[test]
    fn defect_m_w24ip_rev1_bound_block_borrow_conflict() {
        let leg = read_anchor(LEG_RS);
        let Some(start) = leg.find("if park_bound {") else {
            return; // block restructured -- the conflict is gone
        };
        let Some(rel_end) = leg[start..].find("w16_task_census(&gmap, vcpu_cptr)") else {
            return;
        };
        let region = &leg[start..start + rel_end];
        let last_park = region.rfind("park.").map(|i| i + "park.".len());
        let before = match last_park {
            Some(end) => &region[..end],
            None => return, // no park use in the block -- clean
        };
        for tok in [
            "uart_rx",
            "w13_script_off",
            "w14_script_off",
            "w15_script_off",
            "w17_script_off",
            "w17r_script_off",
            "w20_script_off",
            "w21_script_off",
            "w13_script_queued",
            "w20_scq",
        ] {
            assert_eq!(
                bare_use_count(before, tok),
                0,
                "bound block still reads `{tok}` bare while `park` \
                 holds it mutably borrowed -- the union does not \
                 compile vmm_smoke"
            );
        }
    }

    /// F-W24IP-REV-2 (m): the scope claim is falsified by the
    /// lane's own bytes -- the sidecar header claims `(vmm_smoke
    /// only; zero kernel/src/shared/init/tools bytes)` then
    /// lists `init/src/loader.rs` three bullets later; the
    /// TRACK-U row's claims cell carries the same zero-init
    /// phrase while its own re-aim cell names the loader edit;
    /// the lane doc omits the loader delta entirely. FIXED:
    /// no impl surface still carries `zero
    /// kernel/src/shared/init`, and the lane doc names
    /// `stage_span`/`loader.rs`.
    #[test]
    fn defect_m_w24ip_rev2_scope_claim_names_loader() {
        let side = read_anchor(LANE_SIDECAR);
        let doc = read_anchor(LANE_DOC);
        let tracker = read_anchor(TRACKER);
        let row = tracker
            .lines()
            .find(|l| l.contains("| w24-init-progress |"))
            .unwrap_or("");
        for (name, text) in [
            ("impl sidecar", side.as_str()),
            ("lane doc", doc.as_str()),
            ("TRACK-U impl row", row),
        ] {
            assert!(
                !text.contains("zero kernel/src/shared/init"),
                "{name} still claims zero init bytes while \
                 init/src/loader.rs was edited"
            );
        }
        assert!(
            doc.contains("stage_span") || doc.contains("loader.rs"),
            "lane doc still omits the loader delta"
        );
    }

    /// F-W24IP-REV-3 (n): the stage_span re-aim cites "the
    /// loader's own denial line on the merged tip names the
    /// re-measured demand: 129" -- but no committed log carries
    /// `[loader] staging demand` for this lane, and neither the
    /// sidecar nor the doc records where the 129/130 were
    /// measured. (The numbers independently re-derive exact from
    /// the rebuilt ELFs -- the citation itself is uncommitted.)
    /// FIXED: the impl sidecar or doc carries `staging demand`
    /// (or `staging-demand`) naming the measurement, or a
    /// committed w24-init-progress log carries the denial line.
    #[test]
    fn defect_n_w24ip_rev3_demand_provenance_committed() {
        let side = read_anchor(LANE_SIDECAR);
        let doc = read_anchor(LANE_DOC);
        let carrier = read_anchor(CARRIER_LOG);
        let noprobes = read_anchor(NOPROBES_LOG);
        let recorded = ["staging demand", "staging-demand"]
            .iter()
            .any(|n| side.contains(n) || doc.contains(n));
        let denial_committed = ["[loader] staging demand"]
            .iter()
            .any(|n| carrier.contains(n) || noprobes.contains(n));
        assert!(
            recorded || denial_committed,
            "stage_span provenance still uncommitted -- no surface \
             carries `staging demand` and no committed log carries \
             the loader denial line"
        );
        // Re-anchor the load-bearing truth: the re-aim numbers
        // still read 129 -> 130.
        let ld = read_anchor(LOADER_RS);
        assert!(ld.contains("demand: 129"));
        assert!(ld.contains("limit: 4096")); /* heal (w25-heal-mechanical, AMBIENT_RED L1321): limit: 4018->limit: 4096 -- armed literal superseded by the live 3840..4096 repartition */
    }
}
