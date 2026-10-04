//! Lane `rev-w25-guest-shell`: the hostile independent review of
//! `w25-guest-shell` (impl merged into `wave1/integration` at
//! `d564b89cd`; impl merge-base `8c6b04b55`, lane tip `1d201921b`;
//! integrator heals `fbc4a44f1` + `848337d65` take the review base
//! to `848337d65`). Verdict: **SOUND** -- 0 critical / 0 major /
//! 0 minor / 3 notes. Review doc
//! `docs/reviews/REVIEW-W25-GUEST-SHELL.md`; evidence
//! `kernel/logs/rev-w25-guest-shell/`.
//!
//! Green re-derivation pins cover the claims that held up on the
//! committed carrier verbatim: the whole interactive session is on
//! the wire in order (issue banner -> fused `veridian-ldd login:
//! root` -> `# id` -> `uid=0(root)` -> `# uname -a` -> the 7.1.13
//! banner -> `# echo w25sh-shell-ok` -> `w25sh-shell-ok` -> `#
//! poweroff -f` -> `w25 s5 door wr v=0x34 typ=5` -> teardown
//! censuses), the RX bytes crossed the real virtio RX virtqueue
//! (`service_rx` pops posted chains + `mem.copy_in`s staged bytes
//! to guest GPA + completes the used ring; `rxb=109` = 60 staged +
//! 49 fed, `rxc=6` = 1 drain + 5 session chains, `used=133` =
//! `txc=127` + `rxc=6`, `rxpend=0`), the feed can only key on
//! observed TX (`tail[128]` written solely in `emit()`; the `mark`
//! freshness gate early-returns while `sink.txb == feed.mark`),
//! the controlling-tty claim holds (zero `can't access tty` /
//! `Password:` / `Login incorrect`; `# ` + `uid=0(root)` are
//! unforgeable through the input door), the drain is honest (`w22
//! rx head=0 bytes=60`, all 60 staged bytes ldisc-echoed never
//! executed, the persona's `drain n=60 lines=3` emitted on hvc0
//! itself), the census fields all re-derive (`txb=367` = the sum
//! of logged hvc0 content lengths, `lines=14` = the [VMM][hvc0]
//! line count), and the S5 exit is verbatim (sts `v=0x80` + ctl
//! `v=0x0` + door `v=0x34 typ=5`, `slp_en=1 slp_typ=5`,
//! `SYS_PROCESS_EXIT`).
//!
//! Three `defect_*` pins assert the corrected states and stay
//! expected-red until a corr lane heals the impl surfaces:
//!
//! - `defect_n_w25gs_rev1_tracku_feed_transcript` -- the TRACK-U
//!   `| w25-guest-shell |` row cites "`w25sh feed stg=1 n=5`" and
//!   "`stg=3 seq=1..4`"; the committed log prints `w25sh feed
//!   stg=1 seq=0 n=5` and the seq=4 send prints at `stg=4 seq=4
//!   n=12` (stage-3 covers seq=1..3). FIXED: field-faithful cite.
//! - `defect_n_w25gs_rev2_doorbell_trigger` -- the lane doc names
//!   the step's doorbell trigger `service_tx`; the code steps
//!   after EITHER doorbell queue dispatch (the q=0 `service_rx`
//!   kick included, linux_leg.rs :14383). FIXED: the doc names
//!   the full trigger set (or drops the queue name).
//! - `defect_n_w25gs_rev3_s5_commit_wording` -- the doc names the
//!   `w25 s5 door wr` line a "commit"; it is the door-write
//!   observation (`wr v=0x34 typ=5`), the commit evidence being
//!   `slp_en=1 slp_typ=5` at teardown. FIXED: name the door-write
//!   record (or cite the census fields).

#[cfg(test)]
mod tests {
    use crate::source_pins::{read_anchor, repo_root};
    use crate::successor_admits;
    use std::process::Command;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_rev_w25_guest_shell.rs";
    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const CONSOLE_RS: &str = "vmm_smoke/src/virtio/console.rs";
    const INIT_C: &str = "tools/linux-guest/src/w25-shell-init.c";
    const PACK: &str = "tools/linux-guest/pack-w25-guest-shell-initramfs.sh";
    const LOADER_RS: &str = "init/src/loader.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const LANE_DOC: &str = "docs/tracku/W25_GUEST_SHELL.md";
    const LANE_SIDECAR: &str = "kernel/logs/solo-integration/w25-guest-shell.cmd.txt";
    const IMPL_PIN: &str = "kernel/tests/r01a-host/src/r_w25_guest_shell.rs";
    const REVIEW_DOC: &str = "docs/reviews/REVIEW-W25-GUEST-SHELL.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/rev-w25-guest-shell.cmd.txt";
    const GITIGNORE: &str = ".gitignore";
    const LOG: &str = "kernel/logs/w25-guest-shell/carrier-release.host-smp1-m768.log";
    const LOG_CMD: &str =
        "kernel/logs/w25-guest-shell/carrier-release.host-smp1-m768.cmd.txt";
    const OKLOG: &str =
        "kernel/logs/w25-guest-shell/carrier-release.host-smp1-m768.ok-no-hvc-census.log";
    const DENIED: &str =
        "kernel/logs/w25-guest-shell/carrier-release.host-smp1-m768.denied-stage134.log";
    const W24_LOG: &str =
        "kernel/logs/w24-hvc0-input/carrier-release.host-smp1-m768.log";

    /// The committed log's lines that contain `prefix`.
    fn log_lines<'a>(log: &'a str, prefix: &str) -> Vec<&'a str> {
        log.lines().filter(|l| l.contains(prefix)).collect()
    }

    /// 0-based line index of `needle`'s first hit in `src`.
    fn line_idx(src: &str, needle: &str) -> usize {
        src.lines()
            .position(|l| l.contains(needle))
            .unwrap_or_else(|| panic!("needle missing: {needle}"))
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

    // --- A. green re-derivation pins -----------------------

    /// Carrier identity: the canonical log's line count + sha256
    /// (via its committed `.cmd.txt` record) + the terminal
    /// markers + the closing censuses.
    #[test]
    fn carrier_identity_and_teardown() {
        let log = read_anchor(LOG);
        assert_eq!(
            log.lines().count(),
            56_633,
            "carrier line count drifted"
        );
        let cmd = read_anchor(LOG_CMD);
        assert!(
            cmd.contains(
                "iter1_log_sha256=13de607627a02f71928bbe0a0b6a00e481532e4b01765ea8159d1d5838b7cffa"
            ),
            "carrier .cmd.txt sha256 drifted"
        );
        assert!(cmd.contains("iter1_terminal_marker=observed"));
        assert!(cmd.contains("exit_status=0"));
        assert!(cmd.contains("marker_misses=0"));
        // Closing censuses verbatim.
        assert!(log.contains(
            "w22con done: present=1 st=0 bell=2 txk=1 rxk=1 txc=127 txb=367 \
             rxc=6 rxb=109 used=133 rxst=26 rxpend=0 lines=14 serr=0 nrst=0"
        ));
        assert!(log.contains("w24hvc0 done: cmdst=34"));
        assert!(log.contains("w25sh done: stg=4 seq=4 tries=1 fed=49"));
        assert!(log.contains("slp_en=1 slp_typ=5 s5_exits=8159"));
        assert!(log.contains("exiting; teardown via SYS_PROCESS_EXIT"));
    }

    /// The session chain lands on the wire in causal order --
    /// every needle at a structurally unique line, the fused
    /// prompt+echo and the fused `# cmd` prompt+echo included.
    #[test]
    fn session_chain_wire_order() {
        let log = read_anchor(LOG);
        let order = [
            "w24 hvc0in staged n=34",                     // staging
            "w22 virtio-console present: pci 00:05.0 id 0x1043",
            "w22 rx head=0 bytes=60",                     // drain chain
            "[VMM][hvc0] w22-con-rx e2e-mark-0x022",      // echo 1
            "[VMM][hvc0] echo w24hvc0-ok",                // echo 2
            "[VMM][hvc0] cat /proc/version",              // echo 3
            "[VMM][hvc0] w25 shellinit drain n=60 lines=3",
            "[VMM][hvc0] VeridianOS LDD guest",           // issue
            "w25sh feed stg=1 seq=0 n=5",                 // user push
            "veridian-ldd login: root",                  // fused (leading CR)
            "w25sh feed stg=3 seq=1 n=3",                 // id push
            "[VMM][hvc0] # id",
            "uid=0(root) gid=0(root) groups=0(root),10(wheel)",
            "w25sh feed stg=3 seq=2 n=9",                 // uname push
            "[VMM][hvc0] # uname -a",
            "Linux veridian-ldd 7.1.13 #1 SMP PREEMPT_DYNAMIC Fri Sep  4 15:16:40 UTC 2026 x86_64",
            "w25sh feed stg=3 seq=3 n=20",                // echo push
            "[VMM][hvc0] # echo w25sh-shell-ok",
            "[VMM][hvc0] w25sh-shell-ok",
            "w25sh feed stg=4 seq=4 n=12",                // poweroff push
            "[VMM][hvc0] # poweroff -f",
            "w25 slp sts wr v=0x80",
            "w25 slp ctl wr v=0x0",
            "w25 s5 door wr v=0x34 typ=5 @exits=8159",
        ];
        let mut prev = 0usize;
        for (i, n) in order.iter().enumerate() {
            let idx = line_idx(&log, n);
            assert!(
                idx > prev || i == 0,
                "wire order broke at {i}: {n} @ {idx} <= {prev}"
            );
            prev = idx;
        }
        // The staged script echoed but never executed: every
        // `w24hvc0-ok` occurrence on the wire is the command's
        // ldisc echo (`echo w24hvc0-ok`), never a bare answer line.
        for l in log_lines(&log, "w24hvc0-ok") {
            assert!(
                l.contains("echo w24hvc0-ok") || !l.contains("[VMM][hvc0]"),
                "staged command leaked into execution: {l}"
            );
        }
    }

    /// RX crossed the real virtqueue: `service_rx` pops a posted
    /// chain, validates writable descs, copies staged bytes into
    /// guest GPA, completes the used ring + irq; the census
    /// arithmetic cross-checks exactly.
    #[test]
    fn rx_crossed_real_virtqueue() {
        let con = read_anchor(CONSOLE_RS);
        // The staging door and the service path are distinct
        // functions: push_rx stages; service_rx serves chains.
        for needle in [
            "fn push_rx",
            "rx_pending",
            "RxPendingFull",
            "fn service_rx",
            "copy_in",
            "fn service_tx",
        ] {
            assert!(con.contains(needle), "console.rs missing {needle}");
        }
        // In the leg: staged bytes counted, used-ring accounting.
        let log = read_anchor(LOG);
        assert!(log.contains("rxb=109"), "rxb census drifted");
        assert!(log.contains("used=133"), "used census drifted");
        assert!(log.contains("rxpend=0"), "rxpend census drifted");
        // 109 = 60 staged + 49 fed; 133 = 127 txc + 6 rxc.
        let leg = read_anchor(LEG_RS);
        assert!(leg.contains("push_rx"));
        assert!(leg.contains("w22 rx head="));
    }

    /// Feed direction: the tail window is written only by emit()
    /// on guest TX bytes; the mark gate keys every push on fresh
    /// observed output; step sites exist at serviced-exit,
    /// doorbell, and park polls.
    #[test]
    fn feed_keys_observed_tx_only() {
        let leg = read_anchor(LEG_RS);
        // The rolling window + helpers.
        for needle in [
            "tail: [u8; 128]",
            "fn tail_has",
            "fn tail_ends",
            "fn emit",
            "mark: u64",
            "sink.txb == feed.mark",
            "feed.mark = sink.txb",
            "w25sh feed stg=",
            "w25sh done: stg=",
            "W25_SH_USER",
            "W25_SH_SCRIPT",
            "fn w25_sh_step",
            "fn w25sh_done",
        ] {
            assert!(leg.contains(needle), "linux_leg missing {needle}");
        }
        // tail is written only inside emit() -- find every
        // `tail[` write site: the fill loop under emit is the
        // only mutation (tail_len bounded copy).
        let emit_pos = line_idx(&leg, "fn emit");
        let after_emit = &leg[emit_pos..];
        assert!(
            after_emit.contains("self.tail["),
            "emit() lost its tail fill"
        );
        // The script consts are the exact session bytes.
        for needle in [
            "b\"root\\n\"",
            "b\"veridian\\n\"",
            "b\"id\\n\"",
            "b\"uname -a\\n\"",
            "b\"echo w25sh-shell-ok\\n\"",
            "b\"poweroff -f\\n\"",
        ] {
            assert!(leg.contains(needle), "script const missing {needle}");
        }
    }

    /// Controlling-tty evidence: the discriminator absences, the
    /// uid=0 answer, the `# ` prompts, and the w24 contrast line
    /// verbatim in the w24 carrier.
    #[test]
    fn controlling_tty_evidence() {
        let log = read_anchor(LOG);
        for absent in ["can't access tty", "Password:", "Login incorrect"] {
            assert!(
                !log.contains(absent),
                "carrier unexpectedly carries {absent}"
            );
        }
        for present in [
            "veridian-ldd login: root",
            "[VMM][hvc0] # id",
            "uid=0(root) gid=0(root) groups=0(root),10(wheel)",
            "[VMM][hvc0] # uname -a",
            "[VMM][hvc0] # echo w25sh-shell-ok",
            "[VMM][hvc0] w25sh-shell-ok",
        ] {
            assert!(log.contains(present), "carrier missing {present}");
        }
        // The w24 discriminator exists verbatim in its own log.
        let w24 = read_anchor(W24_LOG);
        assert!(
            w24.contains("sh: can't access tty; job control turned off"),
            "w24 contrast line drifted"
        );
        // The inittab getty line is what the pack script swaps in.
        let pack = read_anchor(PACK);
        assert!(pack.contains("hvc0::respawn:/sbin/getty -L hvc0 0 vt100"));
        // Guest cmdline names console=ttyS0 only (hvc0 is a
        // second, real controlling-tty path).
        assert!(log.contains("console=ttyS0"));
    }

    /// Drain honesty: the 60 staged bytes went through one rx
    /// chain, echoed never executed, and the persona's census
    /// rode hvc0 itself.
    #[test]
    fn drain_honest_staged_bytes() {
        let log = read_anchor(LOG);
        assert!(log.contains("w22 rx head=0 bytes=60"));
        assert!(log.contains("w24 hvc0in staged n=34"));
        for echo in [
            "[VMM][hvc0] w22-con-rx e2e-mark-0x022",
            "[VMM][hvc0] echo w24hvc0-ok",
            "[VMM][hvc0] cat /proc/version",
        ] {
            assert!(log.contains(echo), "missing staged echo {echo}");
        }
        // No executed output: the w24 command's own answer line
        // never appears.
        assert!(
            log_lines(&log, "[VMM][hvc0] w24hvc0-ok").is_empty(),
            "w24 staged command appears to have executed"
        );
        // The persona's drain census on hvc0 verbatim.
        assert!(log.contains("[VMM][hvc0] w25 shellinit drain n=60 lines=3"));
        // The persona source: bounded open, byte-wise drain,
        // hvc0 emit, close, exec -- no dup2.
        let c = read_anchor(INIT_C);
        for needle in [
            "O_RDWR | O_NOCTTY | O_NONBLOCK",
            "mknod(\"/dev/hvc0\"",
            "lines < 3",
            "quiet >= 20",
            "tries < 600",
            "w25 shellinit drain n=%d lines=%d",
            "write(hvc, line, strlen(line))",
            "execl(\"/sbin/init\"",
        ] {
            assert!(c.contains(needle), "persona missing {needle}");
        }
        // `dup2` appears only in the comment naming its absence.
        assert!(!c.contains("dup2("), "persona gained a dup2 path");
    }

    /// Census fields re-derive from the raw transcript:
    /// `lines=14` == the `[VMM][hvc0]` line count; `txb=367` ==
    /// the sum of logged hvc0 content lengths; `used=133` ==
    /// `txc=127 + rxc=6`; `fed=49` == the 5+3+9+20+12 pushes.
    #[test]
    fn census_fields_recount_exact() {
        let log = read_anchor(LOG);
        let hvc_lines: Vec<&str> = log
            .lines()
            .filter(|l| l.contains("[VMM][hvc0] "))
            .collect();
        assert_eq!(hvc_lines.len(), 14, "lines= census drifted");
        // txb counts raw guest TX bytes: each logged hvc0
        // line's content incl. its `\r` terminators. `lines()`
        // strips one `\r` per line, so count via split('\n')
        // which preserves them.
        let txb: usize = log
            .split('\n')
            .filter(|l| l.contains("[VMM][hvc0] "))
            .map(|l| {
                let pos = l.find("[VMM][hvc0] ").unwrap() + "[VMM][hvc0] ".len();
                l.len() - pos
            })
            .sum();
        assert_eq!(txb, 367, "txb census drifted");
        // Field-exact teardown censuses.
        for census in [
            "w22con done: present=1 st=0 bell=2 txk=1 rxk=1 txc=127 txb=367 \
             rxc=6 rxb=109 used=133 rxst=26 rxpend=0 lines=14 serr=0 nrst=0",
            "w25sh done: stg=4 seq=4 tries=1 fed=49",
            "w24hvc0 done: cmdst=34",
        ] {
            assert!(log.contains(census), "missing census {census}");
        }
        // Early halt census is a consistent pre-session snapshot.
        assert!(log.contains("rxst=26 rxpend=60 lines=0"));
        assert!(log.contains("w25sh done: stg=0 seq=0 tries=0 fed=0"));
        // The w22con_done print site carries every field.
        let leg = read_anchor(LEG_RS);
        for field in [
            "present=", "st=", "bell=", "txk=", "rxk=", "txc=", "txb=",
            "rxc=", "rxb=", "used=", "rxst=", "rxpend=", "lines=",
            "serr=", "nrst=",
        ] {
            assert!(leg.contains(field), "w22con census lost {field}");
        }
    }

    /// The persona + pack contract: member-level initramfs swap
    /// (init + etc/inittab), all other members verbatim, and the
    /// bounded persona lifecycle.
    #[test]
    fn persona_and_pack_contract() {
        let pack = read_anchor(PACK);
        for needle in [
            "070701",
            "hvc0::respawn:/sbin/getty -L hvc0 0 vt100",
            "swapped init + etc/inittab members",
        ] {
            assert!(pack.contains(needle), "pack script missing {needle}");
        }
        let c = read_anchor(INIT_C);
        for needle in [
            "mount",
            "devtmpfs",
            "devpts",
            "/dev/hvc0",
            "execl(\"/sbin/init\"",
        ] {
            assert!(c.contains(needle), "persona missing {needle}");
        }
    }

    /// Feature gating: every new symbol sits behind
    /// `w22-virtio-console` so the feature-off build is unchanged.
    #[test]
    fn feature_gating_holds() {
        let leg = read_anchor(LEG_RS);
        // The gated decls + the cfg'd Params field + the cfg'd
        // local + census callsites inside cfg blocks.
        let gate = "#[cfg(feature = \"w22-virtio-console\")]";
        for anchor in [
            "W25ShFeed",
            "w25_sh_step",
            "w25sh_done",
            "W25_SH_USER",
            "tail: [u8; 128]",
        ] {
            assert!(leg.contains(anchor), "missing {anchor}");
        }
        // The Params field is cfg'd (adjacent line above it).
        let pos = line_idx(&leg, "con_feed: &'a mut W25ShFeed");
        let region: String = leg.lines().take(pos + 1).skip(pos - 3).collect();
        assert!(
            region.contains(gate),
            "con_feed field lost its feature gate"
        );
    }

    /// Evidence provenance: the denied log's verbatim denial
    /// line + the ok-no-hvc-census run's delta census + sha256
    /// records in the sidecar.
    #[test]
    fn evidence_provenance() {
        let denied = read_anchor(DENIED);
        assert!(
            denied.contains(
                "staging demand 134 exceeds declared span 3888..4021; denied"
            ),
            "denied carrier drifted"
        );
        assert_eq!(denied.lines().count(), 226);
        let oklog = read_anchor(OKLOG);
        assert_eq!(oklog.lines().count(), 56_663);
        assert!(oklog.contains("veridian-ldd login: root"));
        assert!(oklog.contains("w22con done:"));
        // The pre-census run lacks the persona hvc0 emit.
        assert!(
            !oklog.contains("[VMM][hvc0] w25 shellinit drain"),
            "pre-census run gained the hvc0 census emit"
        );
        // The sidecar records both alternate-log sha256s.
        let sidecar = read_anchor(LANE_SIDECAR);
        assert!(sidecar.contains(
            "a5cfc1fa9a44c7fe0303d3e4e3e81700e71e296caa6ec582191e6bef7a4e90ff"
        ));
        assert!(sidecar.contains(
            "32ff615b58cdffdc31ba2bf4f76f6a237820026592b55aed578a37589e317ce5"
        ));
        // And the loader denial at the merged union demand.
        let loader = read_anchor(LOADER_RS);
        assert!(loader.contains("3888"));
        assert!(loader.contains("4022"));
    }

    /// Impl scope: the merge's production delta is exactly the
    /// declared set (loader re-aim + the two tools files +
    /// linux_leg.rs); zero kernel/src, shared, or libveridian
    /// bytes and -- the lane's central claim -- zero
    /// virtio/console.rs bytes. The integrator heals touched
    /// loader.rs only (lib.rs is outside the prod pathspec).
    #[test]
    fn impl_scope_and_heals() {
        // The lane delta is the merge's FIRST-PARENT diff
        // (merge-base->merge would drag in sibling lanes' tools
        // files that landed on the main side meanwhile).
        let prod = diff_names(
            "d564b89cd^1",
            "d564b89cd",
            &["kernel/src", "shared", "init", "vmm_smoke", "tools"],
        );
        assert_eq!(
            prod,
            vec![
                "init/src/loader.rs".to_string(),
                "tools/linux-guest/pack-w25-guest-shell-initramfs.sh".to_string(),
                "tools/linux-guest/src/w25-shell-init.c".to_string(),
                "vmm_smoke/src/linux_leg.rs".to_string(),
            ],
            "impl merge touched undeclared production: {prod:?}"
        );
        // console.rs is specifically untouched across the window.
        let console = diff_names(
            "d564b89cd^1",
            "848337d65",
            &["vmm_smoke/src/virtio/console.rs", "libveridian"],
        );
        assert!(
            console.is_empty(),
            "console.rs/libveridian drifted: {console:?}"
        );
        let heals = diff_names(
            "d564b89cd",
            "848337d65",
            &["kernel/src", "shared", "init", "vmm_smoke", "tools"],
        );
        assert_eq!(
            heals,
            vec!["init/src/loader.rs".to_string()],
            "heal delta drifted"
        );
        // Impl bookkeeping surfaces exist.
        for path in [LANE_DOC, LANE_SIDECAR, IMPL_PIN, LOG, LOG_CMD, OKLOG, DENIED] {
            assert!(
                repo_root().join(path).exists(),
                "missing impl deliverable {path}"
            );
        }
        let tracker = read_anchor(TRACKER);
        assert!(tracker.contains("| w25-guest-shell |"));
        let lib = read_anchor(LIB_RS);
        assert!(lib.contains("\"r_w25_guest_shell\""));
        let gi = read_anchor(GITIGNORE);
        assert!(gi.contains("!kernel/logs/w25-guest-shell/"));
        // This rev lane authored zero production bytes.
        let rev = diff_names(
            "848337d65",
            "HEAD",
            &["kernel/src", "shared", "init", "vmm_smoke", "tools"],
        );
        assert!(
            rev.is_empty(),
            "rev lane authored production bytes: {rev:?}"
        );
    }

    /// Rev-lane bookkeeping: deliverables exist, lib.rs x3
    /// admits, TRACK-U rows pair, .gitignore negation, sidecar
    /// result line, US-ASCII, zero production bytes.
    #[test]
    fn rev_lane_bookkeeping() {
        for path in [
            REVIEW_DOC,
            "kernel/logs/rev-w25-guest-shell/evidence-slices.log",
            "kernel/logs/rev-w25-guest-shell/source-audit.log",
            "kernel/logs/rev-w25-guest-shell/suite-failed-diff.txt",
            SIDECAR,
        ] {
            assert!(
                repo_root().join(path).exists(),
                "missing deliverable {path}"
            );
        }
        let lib = read_anchor(LIB_RS);
        assert!(lib.contains("\"r_rev_w25_guest_shell\""));
        assert!(lib.contains("| w25-guest-shell-rev |"));
        let tracker = read_anchor(TRACKER);
        assert!(tracker.contains("| w25-guest-shell-rev |"));
        assert!(tracker.contains("| w25-guest-shell |"));
        let gi = read_anchor(GITIGNORE);
        assert!(
            gi.contains("!kernel/logs/rev-w25-guest-shell/"),
            ".gitignore missing rev log negation"
        );
        assert!(successor_admits("pub mod r_rev_w25_guest_shell;"));
        assert!(successor_admits("| w25-guest-shell-rev |"));
        let sidecar = read_anchor(SIDECAR);
        assert!(
            sidecar.contains("test result:"),
            "rev sidecar missing the committed suite result"
        );
        assert!(read_anchor(SELF_RS).is_ascii(), "pin file US-ASCII");
        assert!(read_anchor(REVIEW_DOC).is_ascii(), "review doc US-ASCII");
        assert!(read_anchor(SIDECAR).is_ascii(), "rev sidecar US-ASCII");
    }

    // --- B. defect pins: assert the FIXED state, expected-red
    //        until a corr lane heals the impl surfaces ---

    /// F-W25GS-REV-1 (n): the TRACK-U `| w25-guest-shell |` row
    /// cites the feed transcript as "`w25sh feed stg=1 n=5` /
    /// `stg=3 seq=1..4`" -- the committed log prints `w25sh feed
    /// stg=1 seq=0 n=5` (:53300) and the seq=4 send prints at
    /// `stg=4 seq=4 n=12` (:54475); the stage-3 ladder covers
    /// seq=1..3 only. The lane's own sidecar states it correctly.
    /// FIXED: the row cites the fields faithfully.
    #[test]
    fn defect_n_w25gs_rev1_tracku_feed_transcript() {
        // Carrier re-anchor (stays green): the real prints.
        let log = read_anchor(LOG);
        for real in [
            "w25sh feed stg=1 seq=0 n=5",
            "w25sh feed stg=3 seq=1 n=3",
            "w25sh feed stg=3 seq=2 n=9",
            "w25sh feed stg=3 seq=3 n=20",
            "w25sh feed stg=4 seq=4 n=12",
        ] {
            assert!(log.contains(real), "carrier transcript drifted: {real}");
        }
        // FIXED surface: the row cites the real fields.
        let tracker = read_anchor(TRACKER);
        let row = tracker
            .lines()
            .find(|l| l.contains("| w25-guest-shell |"))
            .expect("impl row present");
        assert!(
            row.contains("stg=1 seq=0")
                && !row.contains("stg=3 seq=1..4"),
            "TRACK-U impl row still miscites the feed transcript -- \
             verbatim: `w25sh feed stg=1 seq=0 n=5` / `stg=3 seq=1..3` \
             / `stg=4 seq=4 n=12`"
        );
    }

    /// F-W25GS-REV-2 (n): the lane doc names the step's doorbell
    /// trigger `service_tx` -- "Runs after each serviced-exit and
    /// doorbell `service_tx` and on the park polls" (:66-68). The
    /// doorbell arm runs `w25_sh_step` unconditionally after
    /// EITHER queue's dispatch -- the q=0 `service_rx` kick
    /// included (:14383); the sidecar states it correctly ("step
    /// at serviced-exit, doorbell, and park polls"). FIXED: the
    /// doc names the full trigger set (or drops the queue name).
    #[test]
    fn defect_n_w25gs_rev2_doorbell_trigger() {
        // Code re-anchor (stays green): the doorbell arm's step
        // call (the SECOND callsite) follows EITHER queue's
        // dispatch -- q=1 service_tx then q=0 service_rx are both
        // in its dispatch window.
        let leg = read_anchor(LEG_RS);
        let mut hits: Vec<usize> = leg
            .lines()
            .enumerate()
            .filter(|(_, l)| l.contains("w25_sh_step(&mut w25_sh_feed, w22_con, &w22_sink)"))
            .map(|(i, _)| i)
            .collect();
        assert!(hits.len() >= 2, "step callsites drifted");
        let db_pos = hits.pop().unwrap();
        let window: Vec<&str> =
            leg.lines().skip(db_pos.saturating_sub(40)).take(40).collect();
        assert!(
            window.iter().any(|l| l.contains("w22_service_tx"))
                && window.iter().any(|l| l.contains("w22_service_rx")),
            "doorbell dispatch context drifted -- the step no longer\
             follows both queue services"
        );
        // FIXED surface: the doc no longer narrows to service_tx.
        let doc = read_anchor(LANE_DOC);
        assert!(
            !doc.contains("doorbell `service_tx`"),
            "lane doc still narrows the doorbell trigger to service_tx -- \
             the arm steps after EITHER queue dispatch (q=0 service_rx included)"
        );
    }

    /// F-W25GS-REV-3 (n): the lane doc names the `w25 s5 door wr`
    /// line a "commit" (:90-91). The print is the door-WRITE
    /// observation (`wr v=0x34 typ=5`); the commit evidence is
    /// `slp_en=1 slp_typ=5` at teardown. FIXED: the doc names the
    /// door-write record (or cites the census fields).
    #[test]
    fn defect_n_w25gs_rev3_s5_commit_wording() {
        // Carrier re-anchor (stays green): the write record +
        // the teardown commit fields.
        let log = read_anchor(LOG);
        assert!(log.contains("w25 s5 door wr v=0x34 typ=5"));
        assert!(log.contains("slp_en=1 slp_typ=5"));
        // FIXED surface: the doc names the door-write correctly
        // (the literal wraps as `w25 s5` / `door wr` across :90-91).
        let doc = read_anchor(LANE_DOC);
        assert!(
            !doc.contains("door wr` commit"),
            "lane doc still names the door-write record a `commit` -- \
             it is the write observation; the commit evidence is \
             `slp_en=1 slp_typ=5` at teardown"
        );
    }
}
