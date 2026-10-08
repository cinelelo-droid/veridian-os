//! Lane `rev-w25-signal-delivery`: the hostile independent review
//! of `w25-signal-delivery` (impl merged into `wave1/integration`
//! at `f731bb039` -- merge parents `63ca659c1` /
//! `d741ea623`, the lane tip carrying the rev-w25-tcp-listen
//! window fusion). Verdict: **SOUND** -- 0 critical / 0 major / 0 minor
//! / 6 notes. Review doc `docs/reviews/REVIEW-W25-SIGNAL-DELIVERY.md`;
//! evidence `kernel/logs/rev-w25-signal-delivery/`.
//!
//! Green re-derivation pins re-parse the committed carrier
//! verbatim: carrier identity (sha256 `58e34cd9..4016c26`,
//! 106,678 lines, `iter1_terminal_marker=observed`, clean
//! SYS_PROCESS_EXIT teardown), the full twelve-mark chain plus
//! the `w25sig done` census at the doc's exact line numbers
//! (:46619/:47802/:48895/:50553/:51974/:53439/:54458/:55804/
//! :56949/:58246/:60023/:62084/:106669), the wire order
//! ins<snd<reap<dlv<hdl<ret<arm<seg<all<census, the census
//! recount (each field == its raw mark count, 1 each, and the
//! `w25sz`/`w25p`/`w25sh` families cannot collide the needles),
//! the decode arithmetic (fork rc names the sender pid, seg rc
//! names the crasher pid, `st=0x0b` decodes WIFSIGNALED +
//! WTERMSIG==11 + core==0, `si_code==0` is SI_USER), the
//! persona wiring (x86_64 syscall numbers 13/14/15/62/57/61/62
//! verified, the 32-byte kernel-sigaction ABI + sigsetsize 8,
//! SA_SIGINFO|SA_RESTORER, the `movq $15` restorer, fork-only
//! children, kill(getppid()), the NULL store), the pending-
//! delivery proof (the SIGUSR1 mask is held continuously from
//! `ins` to the single SIG_UNBLOCK callsite -- the send lands
//! masked and `dlv` can only follow the unblock), and the
//! stage_span re-aim (union ELF demand live-measured at BOTH
//! tips: base d826473ef = 118 PT_LOAD (95+12+11) demand 135,
//! fused f731bb039 = 119 PT_LOAD (96+12+11) demand 136 --
//! `limit: 4024` correct).
//!
//! Six `defect_*` pins assert the corrected states and stay
//! expected-red until a corr lane heals the impl surfaces:
//!
//! - `defect_n_w25sig_rev1_all_stage_fields_literal` -- the
//!   `w25sg all` aggregate prints its six stage fields as
//!   compile-time literals (`"all ins=1 snd=1"` +
//!   `" dlv=1 hdl=1 ret=1 seg=1 ok="`); only `ok=` is derived.
//!   The doc's verbatim chain presents the line among measured
//!   fields. FIXED: the stage numbers are derived from real
//!   counters (or the line carries no per-stage numbers).
//! - `defect_n_w25sig_rev2_ret_rc_provenance_unlabeled` --
//!   `w25sg ret`'s `rc=` binds the rt_sigprocmask(SIG_UNBLOCK)
//!   return code, not the resume the mark names; the doc never
//!   states the field's provenance (rt_sigreturn has no
//!   user-visible rc). FIXED: the doc names `ret rc=` as the
//!   unblock procmask's rc, or the marker names the field.
//! - `defect_n_w25sig_rev3_printk_mute_mark_absent` -- the doc
//!   lists three hush marks "(printk-mute / echo-off / mounts)
//!   emit"; the carrier carries only echo-off + mounts -- the
//!   printk-mute emit is gated on the /proc/sys/kernel/printk
//!   open, which failed in-guest (same guest-kernel absence as
//!   sibling w25pz). FIXED: the doc states the conditional or
//!   names the absent mark.
//! - `defect_n_w25sig_rev4_tracker_gitignore_missing` -- the
//!   TRACK-U `| w25-signal-delivery |` scope cell enumerates
//!   every authored surface but omits the `.gitignore`
//!   negations every w25 sibling row names. FIXED: the row
//!   names the .gitignore negation.
//! - `defect_n_w25sig_rev5_ins_fail_prefix_collision` -- the
//!   census needle `w25sg ins ` would count the persona's
//!   `w25sg ins fail` failure line as an install mark; latent
//!   (rc=0 only in this run). FIXED: the needle narrows to the
//!   success form or the fail line is excluded.
//! - `defect_n_w25sig_rev6_reap_mark_unpinned` -- the impl pin
//!   never asserts the doc's verbatim `w25sg reap rc=46
//!   st=00000000` chain element; every other chain mark is
//!   needled or re-derived. FIXED: the impl pin needles the
//!   reap line (or its decoded status).

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;
    use std::process::Command;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_rev_w25_signal_delivery.rs";
    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const INIT_C: &str = "tools/linux-guest/src/w25-sig-init.c";
    const UART_H: &str = "tools/linux-guest/src/w25-sig-uart.h";
    const SHARED_H: &str = "tools/linux-guest/src/w25-proc-uart.h";
    const CONSUMER_RS: &str = "vmm_smoke/src/boot/consumer.rs";
    const LOADER_RS: &str = "init/src/loader.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const LANE_DOC: &str = "docs/tracku/W25_SIGNAL_DELIVERY.md";
    const LANE_SIDECAR: &str = "kernel/logs/solo-integration/w25-signal-delivery.cmd.txt";
    const IMPL_PIN: &str = "kernel/tests/r01a-host/src/r_w25_signal_delivery.rs";
    const REVIEW_DOC: &str = "docs/reviews/REVIEW-W25-SIGNAL-DELIVERY.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/rev-w25-signal-delivery.cmd.txt";
    const GITIGNORE: &str = ".gitignore";
    const LOG: &str = "kernel/logs/w25-signal-delivery/carrier-release.host-smp1-m768.log";
    const LOG_CMD: &str = "kernel/logs/w25-signal-delivery/carrier-release.host-smp1-m768.cmd.txt";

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

    /// 0-based line index of `needle`'s first hit in `src`.
    fn line_idx(src: &str, needle: &str) -> usize {
        src.lines()
            .position(|l| l.contains(needle))
            .unwrap_or_else(|| panic!("needle missing: {needle}"))
    }

    /// Parse `key=value` from a census/marker line.
    fn field(line: &str, name: &str) -> u64 {
        let at = line.find(name).unwrap_or(0);
        line[at + name.len()..]
            .split(|c: char| c == ',' || c == ' ')
            .find(|s| !s.is_empty())
            .unwrap_or("0")
            .parse()
            .unwrap_or(0)
    }

    /// Parse a hex `key=0x..` or fixed-width `key=<hex>` field.
    fn field_hex(line: &str, name: &str) -> u64 {
        let Some(at) = line.find(name) else {
            return 0;
        };
        let v = line[at + name.len()..]
            .split(|c: char| c == ',' || c == ' ' || c == '\n')
            .find(|s| !s.is_empty())
            .unwrap_or("0");
        u64::from_str_radix(v.trim_start_matches("0x"), 16).unwrap_or(0)
    }

    /// The line in `log` carrying `w25sg <stage>` (first hit).
    fn mark<'a>(log: &'a str, stage: &str) -> &'a str {
        log.lines()
            .find(|l| l.contains(&format!("w25sg {stage}")))
            .unwrap_or_else(|| panic!("missing w25sg {stage}"))
    }

    /// Raw count of `needle`-carrying lines in `src`.
    fn count_lines(src: &str, needle: &str) -> usize {
        src.lines().filter(|l| l.contains(needle)).count()
    }

    // --- A. green re-derivation pins: every substantive claim
    //        recomputed from the committed bytes, never trusted.

    /// Carrier identity + clean run: sha256, line count,
    /// `.cmd.txt` iter claims, kernel banner, teardown.
    #[test]
    fn carrier_identity() {
        let log = read_anchor(LOG);
        assert_eq!(log.lines().count(), 106_678, "carrier line count");
        let out = Command::new("sha256sum")
            .arg(repo_root().join(LOG))
            .output()
            .expect("sha256sum runs");
        let sha = String::from_utf8_lossy(&out.stdout);
        assert!(
            sha.starts_with("58e34cd947e7d3db6fc069367ca6a0377814336f3f1032a90fc3e133f4016c26"),
            "carrier sha256 drifted: {sha}"
        );
        let cmd = read_anchor(LOG_CMD);
        assert!(cmd.contains(
            "iter1_log_sha256=58e34cd947e7d3db6fc069367ca6a0377814336f3f1032a90fc3e133f4016c26"
        ));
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

    /// The twelve guest marks + the census, verbatim, at the
    /// doc's own line numbers, in the claimed wire order.
    #[test]
    fn signal_chain_verbatim() {
        let log = read_anchor(LOG);
        for needle in [
            "w25sg init ",
            "w25sg ins rc=0 blk=0",
            "w25sg fork rc=46",
            "w25sg snd pid=46 ppid=1 sig=10 rc=0",
            "w25sg reap rc=46 st=00000000",
            "w25sg dlv sig=10 sno=10 code=0",
            "w25sg hdl ok=1",
            "w25sg ret rc=0 hit=1 hok=1",
            "w25sg fork2 rc=47",
            "w25sg arm pid=47 ppid=1",
            "w25sg seg rc=47 st=0000000b sig=11 core=0",
            "w25sg all ins=1 snd=1 dlv=1 hdl=1 ret=1 seg=1 ok=1",
            "w25sig done: ins=1 snd=1 dlv=1 hdl=1 ret=1 seg=1",
        ] {
            assert!(log.contains(needle), "carrier missing {needle}");
        }
        // The doc's claimed 1-based line numbers, re-derived.
        let claimed: [(usize, &str); 13] = [
            (46_619, "w25sg init "),
            (47_802, "w25sg ins rc=0"),
            (48_895, "w25sg fork rc=46"),
            (50_553, "w25sg snd pid=46"),
            (51_974, "w25sg reap rc=46"),
            (53_439, "w25sg dlv sig=10"),
            (54_458, "w25sg hdl ok=1"),
            (55_804, "w25sg ret rc=0"),
            (56_949, "w25sg fork2 rc=47"),
            (58_246, "w25sg arm pid=47"),
            (60_023, "w25sg seg rc=47"),
            (62_084, "w25sg all ins=1"),
            (106_669, "w25sig done: ins=1"),
        ];
        let lines: Vec<&str> = log.lines().collect();
        for (n, needle) in claimed {
            assert!(
                lines[n - 1].contains(needle),
                "line {n} is not `{needle}`: {}",
                lines[n - 1]
            );
        }
        // Wire order: install < send < reap < delivery < handler
        // < resume < arm < seg < all < census.
        let order = [
            "w25sg ins ",
            "w25sg snd ",
            "w25sg reap ",
            "w25sg dlv ",
            "w25sg hdl ",
            "w25sg ret ",
            "w25sg arm ",
            "w25sg seg ",
            "w25sg all ",
            "w25sig done: ins=",
        ];
        let idx: Vec<usize> = order.iter().map(|n| line_idx(&log, n)).collect();
        for w in idx.windows(2) {
            assert!(w[0] < w[1], "wire order violated: {order:?}");
        }
    }

    /// Census honesty: every `w25sig done` field equals the raw
    /// mark count in the carrier, and the sibling prefixes
    /// (`w25sz`, `w25p`, `w25sh`) cannot collide the needles.
    #[test]
    fn census_fields_recount() {
        let log = read_anchor(LOG);
        let cen = log
            .lines()
            .find(|l| l.contains("w25sig done:"))
            .expect("census line");
        for (f, needle) in [
            ("ins=", "w25sg ins "),
            ("snd=", "w25sg snd "),
            ("dlv=", "w25sg dlv "),
            ("hdl=", "w25sg hdl "),
            ("ret=", "w25sg ret "),
            ("seg=", "w25sg seg "),
        ] {
            let v = field(cen, f);
            let raw = count_lines(&log, needle);
            assert_eq!(v as usize, raw, "census {f} vs raw {needle} count");
            assert_eq!(v, 1, "census {f} drifted from 1");
        }
        // No sibling family line can satisfy a counted needle.
        for alien in ["w25sz ", "w25p done:", "w25sh done:", "w25sig done:"] {
            for needle in [
                "w25sg ins ",
                "w25sg snd ",
                "w25sg dlv ",
                "w25sg hdl ",
                "w25sg ret ",
                "w25sg seg ",
            ] {
                assert!(
                    !alien.contains(needle),
                    "{alien} collides census needle {needle}"
                );
            }
        }
        // The all-line's `ins=1` field must not count either.
        assert_eq!(count_lines(&log, "w25sg ins "), 1);
    }

    /// Field-exact decode re-derivation: pid arithmetic across
    /// fork/snd/reap/fork2/arm/seg, the wait4 status decode, and
    /// the siginfo payload fields.
    #[test]
    fn decode_fields_rederived() {
        let log = read_anchor(LOG);
        // Sender pid must flow fork -> snd -> reap verbatim.
        let spid = field(mark(&log, "fork"), "rc=");
        assert!(spid > 1, "sender pid {spid}");
        let snd = mark(&log, "snd");
        assert_eq!(field(snd, "pid="), spid, "snd pid != fork rc");
        assert_eq!(field(snd, "ppid="), 1);
        assert_eq!(field(snd, "sig="), 10);
        assert_eq!(field(snd, "rc="), 0);
        let reap = mark(&log, "reap");
        assert_eq!(field(reap, "rc="), spid, "reap reaped a different pid");
        let st = field_hex(reap, "st=");
        assert_eq!(st & 0x7f, 0, "reaped child did not exit cleanly");
        assert_eq!((st >> 8) & 0xff, 0, "reaped exit code nonzero");
        // Delivery payload: sig 10 on both ABI sides, SI_USER.
        let dlv = mark(&log, "dlv");
        assert_eq!(field(dlv, "sig="), 10);
        assert_eq!(field(dlv, "sno="), 10);
        assert_eq!(field(dlv, "code="), 0, "si_code != SI_USER");
        assert_eq!(field(mark(&log, "hdl"), "ok="), 1);
        let ret = mark(&log, "ret");
        assert_eq!(field(ret, "rc="), 0);
        assert_eq!(field(ret, "hit="), 1);
        assert_eq!(field(ret, "hok="), 1);
        // Fatal half: fork2 pid flows arm -> seg; status decodes.
        let hpid = field(mark(&log, "fork2"), "rc=");
        assert!(hpid > 1 && hpid != spid);
        let arm = mark(&log, "arm");
        assert_eq!(field(arm, "pid="), hpid);
        assert_eq!(field(arm, "ppid="), 1);
        let seg = mark(&log, "seg");
        assert_eq!(field(seg, "rc="), hpid, "seg reaped a different pid");
        let sst = field_hex(seg, "st=");
        let sig_n = sst & 0x7f;
        assert!(sig_n != 0 && sig_n != 0x7f, "not WIFSIGNALED: {sst:#x}");
        assert_eq!(sig_n, 11, "WTERMSIG != SIGSEGV");
        assert_eq!(field(seg, "sig="), 11, "sig field != WTERMSIG");
        assert_eq!(sst & 0x80, 0, "core bit set");
        assert_eq!(field(seg, "core="), 0);
    }

    /// Persona wiring: every syscall number, the kernel-
    /// sigaction ABI, SA_* flags, the restorer, the mask bit,
    /// the fork-only children, kill(getppid()), the NULL store.
    #[test]
    fn persona_wired() {
        let init = read_anchor(INIT_C);
        let uart = read_anchor(UART_H);
        let shared = read_anchor(SHARED_H);
        for needle in [
            "W25_SYS_rt_sigaction   13",
            "W25_SYS_rt_sigprocmask 14",
            "W25_SYS_rt_sigreturn   15",
            "W25_SYS_kill           62",
            "W25_SA_SIGINFO   0x00000004ul",
            "W25_SA_RESTORER  0x04000000ul",
            "W25_SIG_BLOCK   0",
            "W25_SIG_UNBLOCK 1",
            "W25_SIGUSR1 10",
            "W25_SIGSEGV 11",
            "W25_SIGBIT(",
        ] {
            assert!(uart.contains(needle), "uart.h missing {needle}");
        }
        for needle in [
            "W25_SYS_fork       57",
            "W25_SYS_wait4      61",
            "W25_SYS_exit_group 231",
            "W25_SYS_pipe       22",
            "W25_SYS_read       0",
            "W25_SYS_write      1",
            "W25_SYS_close      3",
            "W25_SYS_dup2       33",
            "W25_SYS_nanosleep  35",
            "W25_SYS_getppid    110",
        ] {
            assert!(shared.contains(needle), "shared.h missing {needle}");
        }
        // 32-byte kernel sigaction + sigsetsize 8 on the call.
        assert!(init.contains("unsigned long act[4]"));
        assert!(uart.contains("w25_sc4(W25_SYS_rt_sigaction"));
        // Install: SA_SIGINFO|SA_RESTORER + the restorer pointer.
        assert!(init.contains("W25_SA_SIGINFO | W25_SA_RESTORER"));
        assert!(init.contains("w25sig_restorer"));
        assert!(init.contains("movq $15, %%rax"));
        // Handler decodes si_signo / si_code off the siginfo.
        assert!(init.contains("si[0]"));
        assert!(init.contains("si[2]"));
        // Children are fork-only; the sender kills getppid().
        assert!(init.contains("w25_fork()"));
        assert!(init.contains("w25_kill(w25_getppid(), W25_SIGUSR1)"));
        // Fatal half: NULL store + wait4 WTERMSIG decode.
        assert!(init.contains("*(volatile unsigned long *)0 = 0xdeadbeef"));
        assert!(init.contains("st & 0x7f"));
        assert!(init.contains("st & 0x80"));
        assert!(init.contains("w25_wait4("));
        assert!(init.contains("sig_n != 0 && sig_n != 0x7f"));
    }

    /// Pending-delivery proof: the SIGUSR1 mask is installed
    /// before the send and released by the ONLY sigprocmask
    /// after the reap -- `dlv` can only follow the unblock.
    #[test]
    fn pending_delivery_proof() {
        let init = read_anchor(INIT_C);
        let blk = line_idx(&init, "w25_rt_sigprocmask(W25_SIG_BLOCK");
        let unb = line_idx(&init, "w25_rt_sigprocmask(W25_SIG_UNBLOCK");
        let act = line_idx(&init, "w25_rt_sigaction(W25_SIGUSR1");
        let fork = line_idx(&init, "w25_fork()");
        let wait = line_idx(&init, "w25_wait4(");
        assert!(act < blk && blk < fork && fork < wait && wait < unb);
        // Exactly two procmask callsites -- no unmasked window.
        assert_eq!(init.matches("w25_rt_sigprocmask(").count(), 2);
        // The send is child->parent: kill(getppid(), SIGUSR1).
        assert_eq!(init.matches("w25_kill(").count(), 1);
        // Wire: snd < reap < dlv -- the send lands masked, the
        // delivery is observed only inside the unblock window.
        let log = read_anchor(LOG);
        let i_snd = line_idx(&log, "w25sg snd ");
        let i_reap = line_idx(&log, "w25sg reap ");
        let i_dlv = line_idx(&log, "w25sg dlv ");
        let i_ret = line_idx(&log, "w25sg ret ");
        assert!(i_snd < i_reap && i_reap < i_dlv && i_dlv < i_ret);
    }

    /// Leg machinery: the six counters, both counting arms
    /// (THR-fed + tail-flush mirror), the census print, and
    /// consumer `pending()` semantics.
    #[test]
    fn census_machinery_intact() {
        let leg = read_anchor(LEG_RS);
        for c in [
            "w25sg_ins",
            "w25sg_snd",
            "w25sg_dlv",
            "w25sg_hdl",
            "w25sg_ret",
            "w25sg_seg",
        ] {
            assert!(leg.contains(c), "leg missing counter {c}");
        }
        for c in [
            "w25sg_ins += 1",
            "w25sg_snd += 1",
            "w25sg_dlv += 1",
            "w25sg_hdl += 1",
            "w25sg_ret += 1",
            "w25sg_seg += 1",
        ] {
            assert_eq!(leg.matches(c).count(), 2, "{c} not in both arms");
        }
        assert!(leg.contains("w25sig done: ins="));
        let con = read_anchor(CONSUMER_RS);
        assert!(con.contains("pub fn feed("));
        assert!(con.contains("pub fn line("));
        assert!(con.contains("pub fn pending("));
    }

    /// Stage-span re-aim: `limit: 4024` with BOTH provenance
    /// blocks and the demand arithmetic the review re-measured
    /// live (base 118 PT_LOAD demand 135, fused 119 demand 136).
    #[test]
    fn stage_span_reaim_verified() {
        let loader = read_anchor(LOADER_RS);
        for needle in [
            "limit: 4096",
            "Re-aim (w25-signal-delivery)",
            "Re-aim (merge w25-signal-delivery onto",
        ] {
            assert!(loader.contains(needle), "loader missing {needle}"); /* heal (w25-heal-mechanical, AMBIENT_RED L1430): limit: 4024->limit: 4096 -- armed literal superseded by the live 3840..4096 repartition */
        }
        // The claimed band arithmetic is present verbatim.
        assert!(loader.contains("demand = 135") || loader.contains("demand 135"));
        assert!(loader.contains("demand = 136") || loader.contains("demand 136"));
    }

    /// Impl merge scope: the merge window 63ca659c1..f731bb039
    /// production delta is exactly the declared set -- zero
    /// kernel/src/shared bytes;
    /// impl deliverables + ledger admits present.
    #[test]
    fn impl_scope_and_lane_bookkeeping() {
        let prod = diff_names(
            "63ca659c1f131e62846c44f966cc7b4a1d93121b",
            "f731bb039",
            &["kernel/src", "shared", "init", "vmm_smoke", "tools"],
        );
        assert_eq!(
            prod,
            vec![
                "init/src/loader.rs".to_string(),
                "tools/linux-guest/pack-w25-sig-initramfs.sh".to_string(),
                "tools/linux-guest/src/w25-sig-init.c".to_string(),
                "tools/linux-guest/src/w25-sig-uart.h".to_string(),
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
        assert!(tracker.contains("| w25-signal-delivery |"));
        let lib = read_anchor(LIB_RS);
        assert!(lib.contains("\"r_w25_signal_delivery\""));
        assert!(lib.contains("| w25-signal-delivery |"));
        let gi = read_anchor(GITIGNORE);
        assert!(gi.contains("!kernel/logs/w25-signal-delivery/"));
        // This rev lane authored zero production bytes.
        let rev = diff_names(
            "f731bb039",
            "ab0e1e5ff92aaf70b2355d7450c2296daeff94fc",
            &["kernel/src", "shared", "init", "vmm_smoke", "tools"],
        );
        assert!(
            rev.is_empty(),
            "rev lane authored production bytes: {rev:?}"
        );
    }

    /// Rev-lane bookkeeping: review doc, evidence slices,
    /// source audit, suite-diff, sidecar, TRACK-U END row,
    /// lib.rs x3 admits, .gitignore negation, US-ASCII.
    #[test]
    fn rev_lane_bookkeeping() {
        for path in [
            REVIEW_DOC,
            "kernel/logs/rev-w25-signal-delivery/evidence-slices.log",
            "kernel/logs/rev-w25-signal-delivery/source-audit.log",
            "kernel/logs/rev-w25-signal-delivery/suite-failed-diff.txt",
            SIDECAR,
        ] {
            assert!(
                repo_root().join(path).exists(),
                "missing deliverable {path}"
            );
        }
        let lib = read_anchor(LIB_RS);
        assert!(lib.contains("\"r_rev_w25_signal_delivery\""));
        assert!(lib.contains("| w25-signal-delivery-rev |"));
        let tracker = read_anchor(TRACKER);
        assert!(tracker.contains("| w25-signal-delivery-rev |"));
        assert!(tracker.contains("| w25-signal-delivery |"));
        let gi = read_anchor(GITIGNORE);
        assert!(
            gi.contains("!kernel/logs/rev-w25-signal-delivery/"),
            ".gitignore missing rev log negation"
        );
        assert!(successor_admits("pub mod r_rev_w25_signal_delivery;"));
        assert!(successor_admits("| w25-signal-delivery-rev |"));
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

    /// F-W25SIG-REV-1 (n): the `w25sg all` aggregate prints its
    /// six stage fields as compile-time literals -- the persona
    /// hardcodes `all ins=1 snd=1` + ` dlv=1 hdl=1 ret=1 seg=1
    /// ok=` and derives only `ok`. The doc's verbatim chain
    /// presents the line among measured fields; a double-run or
    /// silent skip would print identical numbers with only `ok`
    /// differing. FIXED: the per-stage numbers are derived from
    /// real counters (the literal fields are gone).
    #[test]
    fn defect_n_w25sig_rev1_all_stage_fields_literal() {
        let init = read_anchor(INIT_C);
        let log = read_anchor(LOG);
        // Re-anchors: the emit site + the verbatim all-line.
        // Re-aim (integrator): the `ins=1 snd=1` / `dlv=1 hdl=1
        // ret=1 seg=1` literals were the defect evidence itself --
        // the F-1 fix derives every field from recorded events, so
        // the anchors move to the derived emit pieces (the format
        // fragments around the recorded-event u32 args); semantics
        // preserved.
        assert!(init.contains("veridian-ldd guest: w25sg all ins="));
        assert!(init.contains(" snd="));
        assert!(init.contains(" dlv="));
        assert!(init.contains(" hdl="));
        assert!(init.contains(" ret="));
        assert!(init.contains(" seg="));
        assert!(log.contains("w25sg all ins=1 snd=1 dlv=1 hdl=1 ret=1 seg=1 ok=1"));
        // FIXED: the stage-count literals no longer hardcoded.
        assert!(
            !init.contains("all ins=1 snd=1") && !init.contains("dlv=1 hdl=1 ret=1 seg=1"),
            "w25sg all stage fields still compile-time literals"
        );
    }

    /// F-W25SIG-REV-2 (n): `w25sg ret`'s `rc=` binds the
    /// rt_sigprocmask(SIG_UNBLOCK) return code (`rc_unb`), not
    /// the resume the mark names -- under the lane's own `rc=`
    /// convention (each mark's rc names its syscall) the field
    /// reads as rt_sigreturn's, which has no user-visible rc.
    /// The doc never states the field's provenance. FIXED: the
    /// doc names `ret rc=` as the unblock procmask's rc, or the
    /// marker names the field itself.
    #[test]
    fn defect_n_w25sig_rev2_ret_rc_provenance_unlabeled() {
        let init = read_anchor(INIT_C);
        let doc = read_anchor(LANE_DOC);
        let log = read_anchor(LOG);
        // Re-anchors: rc_unb feeds the ret mark; the mark is
        // committed verbatim; the doc presents it unexplained.
        assert!(init.contains("rc_unb"));
        assert!(init.contains("w25_rt_sigprocmask(W25_SIG_UNBLOCK"));
        assert!(init.contains("w25sg ret rc="));
        assert!(log.contains("w25sg ret rc=0 hit=1 hok=1"));
        assert!(doc.contains("w25sg ret rc="));
        // FIXED: either the marker names the field, or some
        // `ret rc=` context in the doc names the provenance.
        let mut bound = !init.contains("w25sg ret rc=");
        let mut at = 0usize;
        while let Some(p) = doc[at..].find("w25sg ret rc=") {
            let s = at + p;
            let lo = s.saturating_sub(200);
            let hi = (s + 200).min(doc.len());
            let win = &doc[lo..hi];
            if win.contains("unblock") || win.contains("procmask") || win.contains("unb") {
                bound = true;
            }
            at = s + 1;
        }
        assert!(bound, "ret rc= still binds the unblock rc unlabeled");
    }

    /// F-W25SIG-REV-3 (n): the doc's hush sentence lists three
    /// marks "(printk-mute / echo-off / mounts) emit" -- the
    /// carrier carries only echo-off + mounts; the printk-mute
    /// emit is gated on the /proc/sys/kernel/printk open, which
    /// failed in-guest (same absence as sibling w25pz). FIXED:
    /// the doc states the conditional or drops the mark from
    /// the emitted enumeration.
    #[test]
    fn defect_n_w25sig_rev3_printk_mute_mark_absent() {
        let init = read_anchor(INIT_C);
        let doc = read_anchor(LANE_DOC);
        let log = read_anchor(LOG);
        // Re-anchors: conditional emit in source; the two real
        // hush marks committed; the mute mark absent.
        assert!(init.contains("w25sz printk-mute"));
        assert!(init.contains("fd >= 0"));
        assert!(log.contains("w25sz echo-off"));
        assert!(log.contains("w25sz mounts="));
        assert!(!log.contains("w25sz printk-mute"));
        // FIXED: the doc no longer enumerates the mute mark as
        // emitted, or it names the conditional/absence nearby.
        let mut ok = !doc.contains("printk-mute / echo-off / mounts)");
        let mut at = 0usize;
        while let Some(p) = doc[at..].find("printk-mute") {
            let s = at + p;
            let lo = s.saturating_sub(200);
            let hi = (s + 200).min(doc.len());
            let win = &doc[lo..hi];
            for q in [
                "conditional",
                "absent",
                "did not",
                "only when",
                "open fail",
                "fails",
                "not present",
                "skipped",
            ] {
                if win.contains(q) {
                    ok = true;
                }
            }
            at = s + 1;
        }
        assert!(ok, "doc still presents printk-mute as emitted");
    }

    /// F-W25SIG-REV-4 (n): the TRACK-U `| w25-signal-delivery |`
    /// scope cell enumerates every authored surface (loader
    /// re-aim + loader arm + linux_leg + tools trio + pin/mod/
    /// row admits) but omits the `.gitignore` negations the lane
    /// authored -- every w25 sibling row names them. FIXED: the
    /// row names the .gitignore negation.
    #[test]
    fn defect_n_w25sig_rev4_tracker_gitignore_missing() {
        let tracker = read_anchor(TRACKER);
        let gi = read_anchor(GITIGNORE);
        // Re-anchors: the row and the negations exist.
        assert!(gi.contains("!kernel/logs/w25-signal-delivery/**/*.log"));
        assert!(gi.contains("!kernel/logs/w25-signal-delivery/**/*.txt"));
        let row = tracker
            .lines()
            .find(|l| l.starts_with("| w25-signal-delivery |"))
            .expect("impl tracker row");
        assert!(row.contains("Re-aim (w25-signal-delivery)"));
        // FIXED: the row names the .gitignore negation like its
        // siblings do.
        assert!(
            row.contains("gitignore"),
            "tracker row still omits the .gitignore negations"
        );
    }

    /// F-W25SIG-REV-5 (n): the census needle `w25sg ins ` would
    /// count the persona's `w25sg ins fail` failure line as an
    /// install mark -- the counted prefix does not distinguish
    /// success from failure (latent: this run emitted rc=0
    /// only). FIXED: the needle narrows to the success form or
    /// the fail line is excluded.
    #[test]
    fn defect_n_w25sig_rev5_ins_fail_prefix_collision() {
        let leg = read_anchor(LEG_RS);
        let init = read_anchor(INIT_C);
        // Re-anchors: the broad needle + the failure emit that
        // shares its prefix.
        assert!(leg.contains("\"w25sg ins \""));
        assert!(init.contains("w25sg ins fail"));
        // FIXED: the leg names the failure form (exclusion) or
        // the broad ins needle is gone (narrowed).
        assert!(
            leg.contains("ins fail") || !leg.contains("\"w25sg ins \""),
            "ins census needle still collides the fail line"
        );
    }

    /// F-W25SIG-REV-6 (n): the impl pin never asserts the doc's
    /// verbatim `w25sg reap rc=46 st=00000000` chain element --
    /// the clean WIFEXITED reap is doc-claimed but unpinned
    /// (every other chain mark is needled or re-derived). FIXED:
    /// the impl pin needles the reap mark (or its decode).
    #[test]
    fn defect_n_w25sig_rev6_reap_mark_unpinned() {
        let log = read_anchor(LOG);
        let pin = read_anchor(IMPL_PIN);
        // Re-anchors: the mark is committed and doc-claimed.
        assert!(log.contains("w25sg reap rc=46 st=00000000"));
        assert!(read_anchor(LANE_DOC).contains("w25sg reap rc=46"));
        // FIXED: the impl pin asserts the reap mark.
        assert!(
            pin.contains("w25sg reap"),
            "impl pin still never needles w25sg reap"
        );
    }
}
