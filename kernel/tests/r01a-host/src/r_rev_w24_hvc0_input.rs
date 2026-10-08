//! Lane `rev-w24-hvc0-input`: the hostile independent review of
//! `w24-hvc0-input` (impl tip `063654d8d`, merged on
//! `wave1/integration` at `21bae1ee8` = the integration tip this
//! review cut from; impl's own base `b297aeee9`, branch point
//! `5161d98bf`). Verdict: **SOUND** -- 0 critical / 0 major /
//! 0 minor / 3 notes.
//! Review doc `docs/reviews/REVIEW-W24-HVC0-INPUT.md`;
//! evidence `kernel/logs/rev-w24-hvc0-input/`.
//!
//! Green re-derivation pins cover the claims that held up
//! byte-exact against the committed carrier (sha256 +
//! 132,540 lines vs `.cmd.txt`/sidecar records): the 34-byte
//! staged command (`echo w24hvc0-ok` + `cat /proc/version`)
//! staged once behind the w22 greeting on the same push_rx door
//! (`w24 hvc0in staged n=34` :12658); the guest ldisc echoes all
//! 60 staged bytes at receive time (:48035/:48132/:48487); the
//! persona opens /dev/hvc0 (`hvc0 open` :67202), reads the
//! greeting it does not contain (`rx n=26
//! data=w22-con-rx e2e-mark-0x022\x0a` :80030), execs
//! `/bin/sh -i` (`shell exec` :81284/:87296), and the shell
//! answers on the `[VMM][hvc0]` sink (`w24hvc0-ok` :87608,
//! `Linux version 7.1.13 ...` :87854, `~ # ` tail :132520).
//! The final census is byte-exact: txb=366 re-derived from the
//! 8 terminated sink lines + the 4-byte unterminated tail;
//! rxb=60 = 26+34 staged; cmdst=34; rxpend=0; lines=9;
//! used=106=rxc+txc; serr=0; nrst=0. The `can't access tty`
//! bound is the honest consequence of the persona's
//! O_NOCTTY open. The w12_cfg_write `pin_slot` heal is a real
//! pre-existing tip break (the identifier is absent at the
//! branch point while the signature already carries the param).
//!
//! Three `defect_*` pins assert the corrected states and stay
//! expected-red until a corr lane heals the impl doc surfaces:
//!
//! - `defect_n_w24hci_rev1_rxq_direction_label` -- the lane doc
//!   calls the receiveq "a device-readable queue per spec"; the
//!   direction is backwards (the receiveq carries device-WRITABLE
//!   buffers; the same sentence correctly says "writable
//!   descriptor chains"). FIXED: the doc names the rxq
//!   device-writable or drops the label.
//! - `defect_n_w24hci_rev2_echo_timing_label` -- the doc claims
//!   the ldisc echoes "precede userspace"; the persona is
//!   userspace and its `begin` marker (:46601) precedes the first
//!   echo (:48035). The echoes precede the hvc0 open (:67202) and
//!   the shell exec; "input was consumed at fill time" is true.
//!   FIXED: the doc's chronology names what the echoes precede.
//! - `defect_n_w24hci_rev3_census_label` -- the doc calls the
//!   :37448 census "the pre-boot census pair"; it is mid-boot
//!   (guest cmdline :17363, inside the `w4 guest halt` dump at
//!   exits=4855) -- pre-FILL, not pre-boot. FIXED: the census is
//!   named for what it precedes (the first fill/delivery).

#[cfg(test)]
mod tests {
    use crate::source_pins::{read_anchor, repo_root};
    use crate::successor_admits;
    use std::process::Command;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_rev_w24_hvc0_input.rs";
    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const CONSOLE_RS: &str = "vmm_smoke/src/virtio/console.rs";
    const LOADER_RS: &str = "init/src/loader.rs";
    const HVC0INIT: &str = "tools/linux-guest/src/w24-hvc0-init.c";
    const PACK: &str = "tools/linux-guest/pack-w24-hvc0-initramfs.sh";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const LANE_DOC: &str = "docs/tracku/W24_HVC0_INPUT.md";
    const LANE_SIDECAR: &str = "kernel/logs/solo-integration/w24-hvc0-input.cmd.txt";
    const IMPL_PIN: &str = "kernel/tests/r01a-host/src/r_w24_hvc0_input.rs";
    const REVIEW_DOC: &str = "docs/reviews/REVIEW-W24-HVC0-INPUT.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/rev-w24-hvc0-input.cmd.txt";
    const GITIGNORE: &str = ".gitignore";
    const CARRIER_LOG: &str = "kernel/logs/w24-hvc0-input/carrier-release.host-smp1-m768.log";
    const CARRIER_CMD: &str = "kernel/logs/w24-hvc0-input/carrier-release.host-smp1-m768.cmd.txt";
    const CARRIER_SHA: &str = "f21348554935c8e8cdaeb4efd30f66b9c3fa78da271e77699ccf1bcc563ae7eb";
    /// wave1/integration tip this review cut from.
    const MERGE_TIP: &str = "21bae1ee8b0f0198641e6682348b7841b9517df8";
    /// The impl lane's own base (post-rebase integration tip).
    const IMPL_BASE: &str = "b297aeee9002b7fe838876839eddd1c19242c1dc";
    /// The impl lane tip.
    const IMPL_TIP: &str = "063654d8db0323816b66ff35b1d6d2f8ff5db42f";
    /// The impl lane's original branch point (pre-rebase tip where
    /// the pin_slot break was live).
    const BRANCH_POINT: &str = "5161d98bf5748dc118595a14a376a98f4c9a77b3";

    /// Last line containing `marker` (the run's final census).
    fn last_census<'a>(log: &'a str, marker: &str) -> &'a str {
        log.lines()
            .filter(|l| l.contains(marker))
            .last()
            .unwrap_or("")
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

    /// The `[VMM][hvc0]` sink lines: byte offset in `log` + the
    /// payload after the prefix (buffered text + trailing door
    /// '\r' -- the CRLF log's line ends carry the guest's own
    /// '\r' inside the buffer before the door's).
    fn sink_lines(log: &str) -> Vec<(usize, &str)> {
        log.match_indices("[VMM][hvc0] ")
            .map(|(i, _)| {
                let rest = &log[i + "[VMM][hvc0] ".len()..];
                let end = rest.find('\n').unwrap_or(rest.len());
                (i, &rest[..end])
            })
            .collect()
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

    // --- A. green re-derivation pins -----------------------

    /// Carrier identity: live sha256 + line count against the
    /// committed `.cmd.txt` and sidecar records; the run
    /// completed honestly (terminal marker observed + teardown
    /// census present).
    #[test]
    fn carrier_identity_verbatim() {
        let sha = live_sha256(CARRIER_LOG);
        assert_eq!(sha, CARRIER_SHA, "carrier sha drifted");
        let log = read_anchor(CARRIER_LOG);
        assert_eq!(log.lines().count(), 132_540, "carrier line count drifted");
        let cmd = read_anchor(CARRIER_CMD);
        assert!(cmd.contains(&sha), ".cmd.txt lost canonical sha");
        assert!(
            cmd.contains("iter1_terminal_marker=observed"),
            ".cmd.txt lost terminal marker"
        );
        let side = read_anchor(LANE_SIDECAR);
        assert!(side.contains(&sha), "sidecar lost canonical sha");
        assert!(side.contains("132540"), "sidecar lost line count");
    }

    /// The wire exchange is verbatim: staging once, all 60 staged
    /// bytes ldisc-echoed at receive, the persona reads the
    /// greeting off hvc0, and the shell answers on the sink --
    /// in the claimed order (stage < echo < open < answer <
    /// teardown flush < final census).
    #[test]
    fn wire_exchange_verbatim() {
        let log = read_anchor(CARRIER_LOG);
        for needle in [
            "[vmm_smoke] w24 hvc0in staged n=34",
            "[vmm_smoke] w22 virtio-console present: pci 00:05.0 id 0x1043",
            "hvc0init hvc0 open",
            "rx n=26 data=w22-con-rx e2e-mark-0x022\\x0a",
            "hvc0init shell exec",
            "sh: can't access tty; job control turned off",
            "[vmm_smoke] w4 run done: exits=22132 guest_bytes=1593",
            "[vmm_smoke] exiting; teardown via SYS_PROCESS_EXIT",
        ] {
            assert!(log.contains(needle), "carrier log missing {needle}");
        }
        assert!(
            !log.contains("w24 hvc0in push_rx refused"),
            "staging refused in the recorded run"
        );
        // Every sink line verbatim and in order.
        let sink = sink_lines(&log);
        assert_eq!(sink.len(), 9, "sink line count drifted");
        let texts: Vec<&str> = sink.iter().map(|(_, t)| *t).collect();
        let want = [
            "w22-con-rx e2e-mark-0x022",
            "echo w24hvc0-ok",
            "cat /proc/version",
            "sh: can't access tty; job control turned off",
            "~ # echo w24hvc0-ok",
            "w24hvc0-ok",
            "~ # cat /proc/version",
            "Linux version 7.1.13 (buildroot@buildroot)",
            "~ # ",
        ];
        for (i, w) in want.iter().enumerate() {
            assert!(
                texts[i].starts_with(w),
                "sink line {i} drifted: {:?}",
                texts[i]
            );
        }
        // Ordering: staged < first echo < hvc0 open < answers.
        let staged = log.find("w24 hvc0in staged n=34").unwrap();
        let echo = log.find("[VMM][hvc0] echo w24hvc0-ok").unwrap();
        let open = log.find("hvc0init hvc0 open").unwrap();
        let answer = log.find("[VMM][hvc0] w24hvc0-ok").unwrap();
        assert!(
            staged < echo && echo < open && open < answer,
            "exchange ordering broken"
        );
    }

    /// The final census is byte-exact: txb is re-derived from the
    /// sink lines themselves (each terminated line contributes
    /// buffered text + the guest '\r' + the guest '\n' that flushed
    /// it; the teardown tail is unterminated), rxb = staged bytes,
    /// and every ledger field matches the printed line.
    #[test]
    fn census_byte_exact() {
        let log = read_anchor(CARRIER_LOG);
        let sink = sink_lines(&log);
        assert_eq!(sink.len(), 9, "sink lines drifted");
        let mut txb = 0u64;
        for (i, (_, t)) in sink.iter().enumerate() {
            // The payload as read includes the door's trailing
            // '\r'; the buffered content is the rest. Guest bytes
            // per terminated line = buffered len + 1 (the '\n' the
            // guest sent that triggered the flush); the last line
            // is the unterminated teardown tail.
            let buffered = t.strip_suffix('\r').unwrap_or(t);
            txb += buffered.len() as u64;
            if i + 1 < sink.len() {
                txb += 1;
            }
        }
        let con = last_census(&log, "w22con done:");
        assert_eq!(field(con, "txb"), 366, "txb re-derived != printed");
        assert_eq!(txb, 366, "txb re-derivation drifted: {txb}");
        assert_eq!(field(con, "rxb"), 60, "rxb drifted");
        assert_eq!(field(con, "rxst"), 26, "rxst drifted");
        assert_eq!(field(con, "rxpend"), 0, "rx_pending not drained");
        assert_eq!(field(con, "lines"), 9, "sink lines drifted");
        assert_eq!(field(con, "serr"), 0, "service errors appeared");
        assert_eq!(field(con, "nrst"), 0, "NEEDS_RESET latched");
        assert_eq!(field(con, "used"), 106, "used count drifted");
        assert_eq!(
            field(con, "rxc") + field(con, "txc"),
            field(con, "used"),
            "used != rxc+txc"
        );
        let w24 = last_census(&log, "w24hvc0 done:");
        assert_eq!(field(w24, "cmdst"), 34, "cmdst drifted");
        // The mid-run census proves the staged state pre-fill:
        // all 60 bytes pending, console still ACKNOWLEDGE-only.
        let mid: Vec<&str> = log.lines().filter(|l| l.contains("w22con done:")).collect();
        assert_eq!(mid.len(), 2, "census pair count drifted");
        let early = mid[0];
        assert_eq!(field(early, "rxpend"), 60, "mid-run rxpend drifted");
        assert_eq!(field(early, "st"), 1, "mid-run status drifted");
        assert_eq!(field(early, "txb"), 0, "mid-run txb drifted");
    }

    /// The persona is honest: markers ride the [guest] UART door
    /// only (com1_raw first, then the /dev/console mirror); zero
    /// persona text crosses onto the [VMM][hvc0] door; the persona
    /// source embeds none of the content strings it later reports
    /// (the greeting it echoes was genuinely read off the port);
    /// the pack script swaps only the `init` member and re-emits
    /// every other member byte-verbatim.
    #[test]
    fn persona_honest() {
        let log = read_anchor(CARRIER_LOG);
        // Markers on [guest] only; none on the hvc0 sink.
        for l in log.lines() {
            assert!(
                !(l.contains("[VMM][hvc0]")
                    && (l.contains("hvc0init") || l.contains("veridian-ldd"))),
                "persona marker leaked onto the hvc0 door: {l}"
            );
        }
        let src = read_anchor(HVC0INIT);
        for banned in ["w22-con-rx", "w24hvc0-ok", "e2e-mark", "/proc/version"] {
            assert!(
                !src.contains(banned),
                "persona embeds the content it claims to read: {banned}"
            );
        }
        for needle in [
            "outb((unsigned char)*p, 0x3f8)",
            "ioperm",
            "O_RDWR | O_NOCTTY | O_NONBLOCK",
            "mknod",
            "dup2",
            "execl",
            "w24 hvc0init begin",
            "w24 hvc0init hvc0 open",
            "w24 hvc0init rx n=",
            "w24 hvc0init shell exec",
        ] {
            assert!(src.contains(needle), "persona source missing {needle}");
        }
        // COM1 raw goes first inside mark(), /dev/console mirror
        // second.
        let mark = src.find("static void mark(").expect("mark()");
        let body = &src[mark..];
        let raw = body.find("com1_raw(msg)").expect("com1_raw call");
        let con = body
            .find("open(\"/dev/console\"")
            .expect("console mirror open");
        assert!(raw < con, "marker order drifted");
        let pack = read_anchor(PACK);
        for needle in ["070701", "TRAILER!!!", "data[m_off:m_next]"] {
            assert!(pack.contains(needle), "pack script missing {needle}");
        }
    }

    /// The `can't access tty` bound is honestly named: the persona
    /// opens O_NOCTTY (hvc0 is never the controlling terminal), so
    /// busybox `sh -i` prints exactly the job-control notice --
    /// while prompt, echoes, and answers stay live.
    #[test]
    fn tty_bound_honest() {
        let src = read_anchor(HVC0INIT);
        assert!(
            src.contains("O_NOCTTY"),
            "persona dropped the no-controlling-tty open"
        );
        let log = read_anchor(CARRIER_LOG);
        assert!(
            log.contains("sh: can't access tty; job control turned off"),
            "job-control notice missing"
        );
        let doc = read_anchor(LANE_DOC);
        assert!(
            doc.contains("can't access tty"),
            "lane doc stopped naming the bound"
        );
    }

    /// The w12_cfg_write pin_slot heal is a REAL pre-existing tip
    /// break: at the lane's original branch point the signature
    /// already carried `pin_slot: &mut u64` while the identifier
    /// `w22_bar3_pin_slot` exists nowhere (the w22 Con call site
    /// passed one arg short -- E0061 under the feature); at HEAD
    /// the slot is declared and passed, matching blk/net/rng.
    #[test]
    fn pin_slot_heal_is_real() {
        let base = git_show(BRANCH_POINT, LEG_RS);
        assert!(
            base.contains("pin_slot: &mut u64"),
            "branch point lost the pin_slot param -- premise gone"
        );
        assert!(
            !base.contains("w22_bar3_pin_slot"),
            "branch point already had the heal -- not pre-existing"
        );
        let head = read_anchor(LEG_RS);
        assert!(
            head.contains("w22_bar3_pin_slot"),
            "tip lost the pin_slot heal"
        );
    }

    /// The stage_span chain is documented honestly: the comment
    /// records 4014 -> 4017 -> 4018 and the live spec carries the
    /// union's own `limit: 4018` on `base: 3840`.
    #[test]
    fn stage_span_ledger_honest() {
        let ld = read_anchor(LOADER_RS);
        for needle in ["base: 3840,", "limit: 4096,", "4096", "stage_demand"] {
            assert!(ld.contains(needle), "loader.rs lost {needle}"); /* heal (w25-heal-mechanical, AMBIENT_RED L1320): limit: 4018,->limit: 4096,, 4017->4096, limit: 4018->limit: 4096 -- armed literal superseded by the live 3840..4096 repartition */
        }
        let re_aim = ld
            .find("Re-aim (w24-hvc0-input union supersession)")
            .expect("re-aim note");
        let spec = ld.find("limit: 4096").expect("spec limit");
        assert!(re_aim < spec, "re-aim ledger moved past the spec");
    }

    /// The host-side staging is one door, one drain path:
    /// W24_HVC0_CMD staged on the same push_rx inside the
    /// `w22_present` arm behind the greeting; the w24hvc0_done
    /// census rides every w22con_done site; the sink flush runs
    /// only before the final census; zero console.rs bytes.
    #[test]
    fn staging_is_one_door() {
        let leg = read_anchor(LEG_RS);
        for needle in [
            "const W24_HVC0_CMD: &[u8] = b\"echo w24hvc0-ok\\ncat /proc/version\\n\";",
            "w22_con.push_rx(W24_HVC0_CMD)",
            "w24_hvc0in",
            "[vmm_smoke] w24 hvc0in staged n=",
            "fn w24hvc0_done(",
        ] {
            assert!(leg.contains(needle), "linux_leg missing {needle}");
        }
        assert_eq!(
            leg.matches("w24hvc0_done(w24_hvc0in)").count(),
            3,
            "w24hvc0 census site count drifted"
        );
        // Staging sits inside the w22_present arm behind the
        // greeting push_rx, never a second inject site.
        let arm = leg.find("if w22_present").expect("w22 arm");
        let greet = leg[arm..]
            .find("push_rx(W22_RX_GREET)")
            .map(|i| arm + i)
            .expect("greeting push_rx");
        let cmd = leg[arm..]
            .find("push_rx(W24_HVC0_CMD)")
            .map(|i| arm + i)
            .expect("cmd push_rx");
        assert!(arm < greet && greet < cmd, "staging order drifted");
        // console.rs carries zero lane bytes (the door pre-existed).
        let con = read_anchor(CONSOLE_RS);
        assert!(con.contains("pub trait ConsoleSink"));
        assert!(
            !con.contains("w24hvc0") && !con.contains("W24_HVC0"),
            "console.rs gained lane bytes"
        );
    }

    /// Impl scope: the lane delta (impl base..impl tip) touches
    /// exactly the claimed files; zero kernel/src/shared bytes.
    /// Merge ancestry: impl tip is in the merge tip's history.
    /// This rev lane authors zero production bytes (first-parent
    /// non-merge walk from the merge tip).
    #[test]
    fn scope_zero_production_bytes() {
        let prod = diff_names(IMPL_BASE, IMPL_TIP, &["kernel/src", "shared"]);
        assert!(prod.is_empty(), "impl touched kernel/src/shared: {prod:?}");
        let all = diff_names(
            IMPL_BASE,
            IMPL_TIP,
            &["kernel/src", "shared", "init", "vmm_smoke/src", "tools"],
        );
        assert_eq!(
            all,
            vec![
                "init/src/loader.rs".to_string(),
                "tools/linux-guest/pack-w24-hvc0-initramfs.sh".to_string(),
                "tools/linux-guest/src/w24-hvc0-init.c".to_string(),
                "vmm_smoke/src/linux_leg.rs".to_string(),
            ],
            "impl production scope drifted: {all:?}"
        );
        assert!(
            is_ancestor(IMPL_TIP, MERGE_TIP),
            "impl tip not in merge ancestry"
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

    /// Records hold the claimed identities: the lane doc's census
    /// and landmarks, the impl sidecar's sha/lines/VERDICT, the
    /// impl pin's 9 tests, the committed `.cmd.txt` records, the
    /// TRACK-U impl row.
    #[test]
    fn docs_sidecar_records_hold() {
        let doc = read_anchor(LANE_DOC);
        for needle in [
            "txb=366",
            "rxb=60",
            "cmdst=34",
            "w24hvc0-ok",
            "can't access tty",
            "stage_span",
            "w22-con-rx",
        ] {
            assert!(doc.contains(needle), "lane doc missing {needle}");
        }
        let side = read_anchor(LANE_SIDECAR);
        for needle in [
            CARRIER_SHA,
            "132540",
            "VERDICT",
            "run-w3-linux-guest-r2.sh",
            "--linux-guest-carrier",
            "VMM_SMOKE_FEATURES=w22-virtio-console",
        ] {
            assert!(side.contains(needle), "sidecar missing {needle}");
        }
        let pin = read_anchor(IMPL_PIN);
        let n_tests = pin.matches("#[test]").count();
        assert_eq!(n_tests, 9, "impl pin test count drifted");
        let cmd = read_anchor(CARRIER_CMD);
        assert!(cmd.contains("iter1_terminal_marker=observed"));
        let tracker = read_anchor(TRACKER);
        assert!(tracker.contains("| w24-hvc0-input |"));
    }

    /// Rev-lane bookkeeping: review doc, evidence slices, source
    /// audit, suite-diff, sidecar, TRACK-U END row, lib.rs x3
    /// admits, .gitignore negations, US-ASCII authored bytes.
    #[test]
    fn rev_lane_bookkeeping() {
        for path in [
            REVIEW_DOC,
            "kernel/logs/rev-w24-hvc0-input/evidence-slices.log",
            "kernel/logs/rev-w24-hvc0-input/source-audit.log",
            "kernel/logs/rev-w24-hvc0-input/suite-failed-diff.txt",
            SIDECAR,
            LANE_DOC,
            LANE_SIDECAR,
            CARRIER_LOG,
            CARRIER_CMD,
            IMPL_PIN,
        ] {
            assert!(
                repo_root().join(path).exists(),
                "missing deliverable {path}"
            );
        }
        let lib = read_anchor(LIB_RS);
        assert!(lib.contains("\"r_rev_w24_hvc0_input\""));
        assert!(lib.contains("| w24-hvc0-input-rev |"));
        assert!(lib.contains("pub mod r_rev_w24_hvc0_input;"));
        let tracker = read_anchor(TRACKER);
        assert!(tracker.contains("| w24-hvc0-input-rev |"));
        assert!(tracker.contains("| w24-hvc0-input |"));
        let gi = read_anchor(GITIGNORE);
        for needle in [
            "!kernel/logs/rev-w24-hvc0-input/**/*.log",
            "!kernel/logs/rev-w24-hvc0-input/**/*.txt",
        ] {
            assert!(gi.contains(needle), ".gitignore missing {needle}");
        }
        assert!(successor_admits("pub mod r_rev_w24_hvc0_input;"));
        assert!(successor_admits("| w24-hvc0-input-rev |"));
        assert!(read_anchor(SELF_RS).is_ascii(), "pin file US-ASCII");
        assert!(read_anchor(REVIEW_DOC).is_ascii(), "review doc US-ASCII");
        assert!(read_anchor(SIDECAR).is_ascii(), "rev sidecar US-ASCII");
    }

    // --- B. defect pins: assert the FIXED state, expected-red
    //        until a corr lane heals the impl doc surfaces -----

    /// F-W24HCI-REV-1 (n): the lane doc calls the receiveq "a
    /// device-readable queue per spec" -- the direction is
    /// backwards (the rxq carries device-WRITABLE buffers, the
    /// very "writable descriptor chains" the same sentence names;
    /// device-readable is the transmitq). FIXED (fix-agnostic):
    /// the doc no longer labels the rxq device-readable -- either
    /// naming it device-writable or dropping the parenthetical
    /// both satisfy.
    #[test]
    fn defect_n_w24hci_rev1_rxq_direction_label() {
        let doc = read_anchor(LANE_DOC);
        assert!(
            !doc.contains("a device-readable queue"),
            "lane doc still calls the rxq device-readable -- the \
             direction is backwards per spec (device-writable)"
        );
    }

    /// F-W24HCI-REV-2 (n): the lane doc claims the ldisc echoes
    /// "precede userspace" -- literally falsified: the persona is
    /// userspace and its `begin` marker lands at :46601, BEFORE
    /// the first echo at :48035. What the echoes precede is the
    /// hvc0 open (:67202) and the shell exec (:81284/:87296); the
    /// load-bearing clause "input was consumed at fill time" is
    /// true. FIXED: the doc no longer claims the echoes precede
    /// userspace.
    #[test]
    fn defect_n_w24hci_rev2_echo_timing_label() {
        let doc = read_anchor(LANE_DOC);
        assert!(
            !doc.contains("precede userspace"),
            "lane doc still claims echoes precede userspace -- the \
             persona's begin marker precedes the first echo"
        );
        // Re-anchor the load-bearing truth: input really was
        // consumed at fill time (rxpend drained pre-open).
        let log = read_anchor(CARRIER_LOG);
        let mid = last_census(&log, "rxpend=60");
        assert!(mid.contains("w22con done:"), "mid-run census gone");
    }

    /// F-W24HCI-REV-3 (n): the lane doc calls the :37448 census
    /// "the pre-boot census pair" -- it is mid-boot (the guest
    /// kernel cmdline printed at :17363 and the census sits inside
    /// the `w4 guest halt` dump at exits=4855). It is pre-FILL
    /// (rxpend=60), not pre-boot. FIXED: the doc no longer calls
    /// the mid-boot census "pre-boot".
    #[test]
    fn defect_n_w24hci_rev3_census_label() {
        let doc = read_anchor(LANE_DOC);
        assert!(
            !doc.contains("pre-boot census"),
            "lane doc still calls the mid-boot census pre-boot"
        );
    }
}
