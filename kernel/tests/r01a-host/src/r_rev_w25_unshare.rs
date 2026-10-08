//! Lane `rev-w25-unshare`: the hostile independent review
//! of `w25-unshare` (impl merged at `e2f08f05c` --
//! parents `80d0f35ac` integration / `7f38c7014` lane;
//! review cut at `wave1/integration` tip `e2f08f05c`, the
//! merge itself, so every anchor below is verified against
//! the merged tree). Verdict: **REVISE** -- 0 critical /
//! 0 major / 0 minor / 2 notes. Review doc
//! `docs/reviews/REVIEW-W25-UNSHARE.md`; evidence
//! `kernel/logs/rev-w25-unshare/`.
//!
//! Green re-derivation pins re-parse the committed carrier
//! verbatim: carrier identity (sha256
//! `eec01610..48cd2c`, 93,728 lines, Alpine guest kernel
//! 6.6.14-0-virt, clean `[vmm_smoke] exiting; teardown via
//! SYS_PROCESS_EXIT` tail), the full eleven-stage persona
//! mark chain at the carrier's own line numbers (ini
//! :33060 -> nsp :35152 -> uns :36034 -> dif :38567 -> hnm
//! :39977 -> sns :41475 -> npd :42414 -> nnt :43317 -> nus
//! :44199 -> ncb :45103 -> inv :46028 -> all :48253 ->
//! census `w25un done:` :93720, every field =1), the
//! inode-identity proof re-derived (nsp records the boot
//! identities verbatim mnt 4026531841 / pid 4026531836 /
//! net 4026531840 / uts 4026531838; dif re-parses all four
//! post-unshare and the recorded dm=1 du=1 dp=0 dn=0 bits
//! match the recorded inode transitions mnt ->1995 and uts
//! ->1996 with pid/net byte-identical; sns re-parses the
//! same links LIVE post-setns into fresh buffers and
//! compares against the nsp-saved originals -- dm=0 du=0
//! plus gethostname reads "(none)" back, no stale reuse),
//! the unprivileged bounds (the setuid-65534 child's four
//! verbatim rcs over its pipe: NEWPID -1=-EPERM, NEWNET -1,
//! NEWUSER 0 the designed-open door, post-userns atomic
//! NEWUSER|NEWPID|NEWNET -1 -- the order-sensitive
//! refusal is causally downstream of nus's real userns,
//! so NEWUSER=0 is the kernel's real answer not a stub:
//! the guest vmlinux carries unshare_userns /
//! create_user_ns / max_user_namespaces and the
//! npd/nnt -EPERM rcs prove the child genuinely holds no
//! caps; parent unshare(NEWPID|CLONE_PARENT) -22=-EINVAL,
//! the version-invariant invalid combo), the
//! emit-after-check audit (all 11 counted marks emit only
//! after their own rc check via `un_stage_head(&ln,
//! <stage>_ok, "<stage>")`, which inserts `fail` between
//! prefix and stage when !ok -- needle aliasing
//! structurally impossible; failure paths park; the `all`
//! aggregate derives every field from a <stage>_ok), the
//! census discipline (twelve `w25un_<stage>` counters at
//! both scan sites -- THR-line arm + tail-flush mirror --
//! plus the `w25un done:` print; zero fail-exclusion
//! guards), the stage_span prov chain (the loader
//! mega-line's `Re-aim (w25-unshare` entry is
//! verbatim-appended at the END of the oldest-first chain;
//! FEATURED union ELF re-measured by this review on the
//! merged tip: byte-identical sha256
//! `149fc412..db8e92f4`, 142 PT_LOAD pages (117+14+11) =
//! demand 159 -> band `3888..4047` HELD inside fence
//! headroom 4047..4096), the pack byte-identical claim
//! reproduced live (init sha256 `a06437a1..f1ca2`, cpio
//! sha256 `225a8e61..0175ca`), the merge scope (the lane
//! side of `e2f08f05c` carries zero
//! kernel/src/shared/libveridian bytes across its 13
//! sanctioned files), and the negative space (zero `w25un
//! fail`, zero panic/Oops/BUG:/vec=0xd in the carrier).
//!
//! Two `defect_*` pins assert the corrected states and
//! stay expected-red until corr lands:
//!
//! - `defect_n_w25un_rev1_carrier_line_count` -- three
//!   claims surfaces record the carrier as "93,730
//!   lines" (`docs/tracku/W25_UNSHARE.md`, the lane
//!   sidecar `kernel/logs/solo-integration/
//!   w25-unshare.cmd.txt`, and the TRACK-U row) but the
//!   committed carrier is 93,728 lines (wc -l; the
//!   sidecar's own last-line citation is :93728).
//!   Same class as the merged precedent
//!   F-W25RL-REV-5. FIXED: every surface records the
//!   true 93,728.
//! - `defect_n_w25un_rev2_pack_names_thread` -- the pack
//!   script's header describes the parent's invalid
//!   combo as `unshare(CLONE_NEWPID|CLONE_THREAD)`;
//!   the code it packs sends CLONE_NEWPID|CLONE_PARENT
//!   (the lane's own uart.h explains THREAD is NOT the
//!   version-invariant refusal -- NEWPID|THREAD can
//!   answer 0 under caps on 6.x). FIXED: the comment
//!   names the flag the code actually sends.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;
    use std::process::Command;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_rev_w25_unshare.rs";
    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const INIT_C: &str = "tools/linux-guest/src/w25-unshare-init.c";
    const UART_H: &str = "tools/linux-guest/src/w25-unshare-uart.h";
    const SHARED_UART: &str = "tools/linux-guest/src/w25-proc-uart.h";
    const PACK_SH: &str = "tools/linux-guest/pack-w25-unshare-initramfs.sh";
    const LOADER_RS: &str = "init/src/loader.rs";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const LANE_DOC: &str = "docs/tracku/W25_UNSHARE.md";
    const LANE_SIDECAR: &str = "kernel/logs/solo-integration/w25-unshare.cmd.txt";
    const IMPL_PIN: &str = "kernel/tests/r01a-host/src/r_w25_unshare.rs";
    const REVIEW_DOC: &str = "docs/reviews/REVIEW-W25-UNSHARE.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/rev-w25-unshare.cmd.txt";
    const GITIGNORE: &str = ".gitignore";
    const LOG: &str = "kernel/logs/w25-unshare/carrier-release.host-smp1-m768.log";
    const LOG_CMD: &str = "kernel/logs/w25-unshare/carrier-release.host-smp1-m768.cmd.txt";
    const EVIDENCE: &str = "kernel/logs/rev-w25-unshare/evidence-slices.log";
    const AUDIT: &str = "kernel/logs/rev-w25-unshare/source-audit.log";
    const DIFF: &str = "kernel/logs/rev-w25-unshare/suite-failed-diff.txt";

    /// The self-union merge this lane reviews.
    const MERGE: &str = "e2f08f05c";

    /// 0-based line index of `needle`'s first hit in `src`.
    fn line_idx(src: &str, needle: &str) -> usize {
        src.lines()
            .position(|l| l.contains(needle))
            .unwrap_or_else(|| panic!("needle missing: {needle}"))
    }

    /// The 1-based-numbered line of `src` (the carrier's
    /// own numbering).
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

    // --- A. green re-derivation pins: every substantive
    //        claim recomputed from the committed bytes,
    //        never trusted.

    /// Carrier identity + clean run: sha256, line count,
    /// the guest banner, the teardown tail, the runner
    /// record's own claims.
    #[test]
    fn carrier_identity_verbatim() {
        let log = read_anchor(LOG);
        assert_eq!(log.lines().count(), 93_728, "carrier line count");
        assert_eq!(
            sha256_of(LOG),
            "eec016101e4518e070bb7a148078a305d02bfa3c9c1a2ee8ade68c00fc48cd2c",
            "carrier sha256 drifted"
        );
        let cmd = read_anchor(LOG_CMD);
        assert!(cmd.contains("eec016101e4518e070bb7a148078a305d02bfa3c9c1a2ee8ade68c00fc48cd2c"));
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

    /// The eleven-stage persona mark chain + the leg
    /// census, verbatim, at the carrier's own line numbers,
    /// in the claimed wire order. Every counted stage mark
    /// appears exactly once; the census prints exactly
    /// once; zero `w25un fail` marks; the three uncounted
    /// hush marks ride the `w25nz` prefix.
    #[test]
    fn mark_chain_verbatim_and_ordered() {
        let log = read_anchor(LOG);
        let at = |n: usize, needle: &str| {
            let line = line_at(&log, n);
            assert!(line.contains(needle), "line {n} missing {needle:?}: {line}");
            n
        };
        let chain = [
            at(33060, "w25un ini pid=1 ppid=0 ok=1"),
            at(
                35152,
                "w25un nsp mnt=4026531841 pid=4026531836 \
                 net=4026531840 uts=4026531838 ok=1",
            ),
            at(36034, "w25un uns rc=0 ok=1"),
            at(
                38567,
                "w25un dif mnt=4026531995 pid=4026531836 \
                 net=4026531840 uts=4026531996 \
                 dm=1 dp=0 dn=0 du=1 ok=1",
            ),
            at(39977, "w25un hnm rc=0 old=(none) new=w25un-ns ok=1"),
            at(41475, "w25un sns rc1=0 rc2=0 dm=0 du=0 hst=(none) ok=1"),
            at(42414, "w25un npd rc=-1 ok=1"),
            at(43317, "w25un nnt rc=-1 ok=1"),
            at(44199, "w25un nus rc=0 ok=1"),
            at(45103, "w25un ncb rc=-1 ok=1"),
            at(46028, "w25un inv rc=-22 ok=1"),
            at(
                48253,
                "w25un all ini=1 nsp=1 uns=1 dif=1 hnm=1 sns=1 \
                 npd=1 nnt=1 nus=1 ncb=1 inv=1 ok=1",
            ),
            at(
                93720,
                "w25un done: ini=1 nsp=1 uns=1 dif=1 hnm=1 sns=1 \
                 npd=1 nnt=1 nus=1 ncb=1 inv=1 all=1",
            ),
        ];
        for w in chain.windows(2) {
            assert!(w[0] < w[1], "wire order broken");
        }
        // Each counted persona mark emits exactly once.
        for needle in [
            "w25un ini ",
            "w25un nsp ",
            "w25un uns ",
            "w25un dif ",
            "w25un hnm ",
            "w25un sns ",
            "w25un npd ",
            "w25un nnt ",
            "w25un nus ",
            "w25un ncb ",
            "w25un inv ",
            "w25un all ",
        ] {
            assert_eq!(
                log.matches(needle).count(),
                1,
                "mark {needle:?} not singleton"
            );
        }
        // The leg census prints exactly once (teardown);
        // zero fail marks anywhere; the hush marks stay on
        // the uncounted w25nz prefix.
        assert_eq!(log.matches("w25un done:").count(), 1);
        assert_eq!(log.matches("w25un fail").count(), 0);
        assert_eq!(log.matches("w25nz ").count(), 3);
        // Negative space: no kernel death or vec storm.
        for bad in ["panic", "Oops", "BUG:", "vec=0xd"] {
            assert_eq!(log.matches(bad).count(), 0, "carrier has {bad}");
        }
    }

    /// Emit-after-check audit: every counted mark rides
    /// `un_stage_head(&ln, <stage>_ok, "<stage>")` -- the
    /// helper inserts `fail` between prefix and stage when
    /// !ok, so a counted `w25un <stage> ` needle can never
    /// alias a fail mark. Each stage computes its own
    /// <stage>_ok BEFORE the emit call; failure paths park
    /// (or continue for the late bounds after the truth is
    /// already on the wire). The `all` aggregate derives
    /// every field from a <stage>_ok -- zero literals.
    /// Eleven stage calls total (the aggregate composes
    /// its own line, not a stage call).
    #[test]
    fn emit_after_check_audit() {
        let init = read_anchor(INIT_C);
        // un_stage_head emits "w25un " + optional "fail " +
        // the stage name -- aliasing is structurally
        // impossible and the helper itself carries the gate.
        assert!(init.contains("w25_ln_str(ln, \"veridian-ldd guest: w25un \")"));
        assert!(init.contains("w25_ln_str(ln, \"fail \");"));
        // Each counted stage emits via its own *_ok gate,
        // computed on the lines immediately before.
        for stage in [
            "ini", "nsp", "uns", "dif", "hnm", "sns", "npd", "nnt", "nus", "ncb", "inv",
        ] {
            let emit = line_idx(
                &init,
                &format!("un_stage_head(&ln, {stage}_ok, \"{stage}\")"),
            );
            // The ok computation for this stage must exist
            // at or before the emit site.
            let pre: String = init.lines().take(emit).collect();
            assert!(
                pre.contains(&format!("{stage}_ok")),
                "{stage} emits before any {stage}_ok computation"
            );
            // No unconditional emission: the emit site is
            // the ONLY `un_stage_head` carrying this stage
            // name.
            assert_eq!(
                init.matches(&format!("un_stage_head(&ln, {stage}_ok, \"{stage}\")"))
                    .count(),
                1,
                "{stage} has more than one emit site"
            );
        }
        // Exactly eleven stage calls -- the aggregate is
        // composed by hand, not through un_stage_head.
        assert_eq!(init.matches("un_stage_head(&ln, ").count(), 11);
        // The aggregate derives every field from an ok bit.
        assert!(init.contains("ok = ini_ok && nsp_ok && uns_ok && dif_ok && hnm_ok"));
        assert!(!init.contains("\" all ini=1"), "all line hardcodes a field");
    }

    /// (a) Inode identities re-derived: nsp records the
    /// four boot namespaces verbatim (mnt 4026531841 / pid
    /// 4026531836 / net 4026531840 / uts 4026531838 -- the
    /// classic init_nsproxy set) and opens O_RDONLY fds on
    /// mnt+uts to PIN the original objects; dif re-parses
    /// all four post-unshare and the dm/du/dp/dn bits are
    /// computed live from ino2[] vs ino[] -- the carrier's
    /// recorded bits match its recorded inode transitions
    /// exactly (mnt 1841->1995 du; uts 1838->1996; pid/net
    /// byte-identical). sns re-parses LIVE post-setns into
    /// fresh buffers (rm/ruh) and gethostname re-reads
    /// hst_new -- the rejoin compares against the saved
    /// originals, never a stale re-read.
    #[test]
    fn inode_identities_and_rejoin_derived() {
        let init = read_anchor(INIT_C);
        // nsp reads all four links into ino[] and pins fds.
        for needle in [
            "un_read_ns(\"/proc/self/ns/mnt\"",
            "un_read_ns(\"/proc/self/ns/pid\"",
            "un_read_ns(\"/proc/self/ns/net\"",
            "un_read_ns(\"/proc/self/ns/uts\"",
            "w25_open(\"/proc/self/ns/mnt\", O_RDONLY, 0)",
            "w25_open(\"/proc/self/ns/uts\", O_RDONLY, 0)",
        ] {
            assert!(init.contains(needle), "nsp leg missing {needle:?}");
        }
        // dif computes the four bits live from ino2 vs ino.
        for needle in [
            "dm = ino2[0] != ino[0];",
            "dp = ino2[1] != ino[1];",
            "dn = ino2[2] != ino[2];",
            "du = ino2[3] != ino[3];",
            "dif_ok &= (dm == 1 && du == 1 && dp == 0 && dn == 0)",
        ] {
            assert!(init.contains(needle), "dif leg missing {needle:?}");
        }
        // sns: setns through both pinned fds, then a LIVE
        // re-parse + a LIVE gethostname -- compared to the
        // saved ino[]/hst_old originals.
        for needle in [
            "rc1 = w25_setns(fd_m, W25_CLONE_NEWNS);",
            "rc2 = w25_setns(fd_u, W25_CLONE_NEWUTS);",
            "un_read_ns(\"/proc/self/ns/mnt\", rl[0], &rm)",
            "un_read_ns(\"/proc/self/ns/uts\", rl[3],",
            "w25_gethostname(hst_new, 63)",
            "dm = r_ok ? (unsigned long)(rm != ino[0]) : 1;",
            "du = r_ok ? (unsigned long)(ruh != ino[3]) : 1;",
            "un_streq(hst_new, hst_old)",
        ] {
            assert!(init.contains(needle), "sns leg missing {needle:?}");
        }
        // The carrier's recorded bits are arithmetically
        // consistent with its recorded inode ids.
        let log = read_anchor(LOG);
        let nsp = line_at(&log, 35152);
        assert!(nsp.contains("mnt=4026531841"));
        assert!(nsp.contains("uts=4026531838"));
        assert!(nsp.contains("pid=4026531836"));
        assert!(nsp.contains("net=4026531840"));
        let dif = line_at(&log, 38567);
        assert!(dif.contains("mnt=4026531995")); // changed -> dm=1
        assert!(dif.contains("uts=4026531996")); // changed -> du=1
        assert!(dif.contains("pid=4026531836")); // same -> dp=0
        assert!(dif.contains("net=4026531840")); // same -> dn=0
        assert!(dif.contains("dm=1 dp=0 dn=0 du=1"));
        let sns = line_at(&log, 41475);
        assert!(sns.contains("rc1=0 rc2=0 dm=0 du=0 hst=(none)"));
    }

    /// (b) The unprivileged bounds are verbatim: nsc_kid
    /// setuid(65534)s first (dropping every cap -- the
    /// npd/nnt -EPERM answers prove the drop was real),
    /// then records four unshare rcs in order NEWPID ->
    /// NEWNET -> NEWUSER -> NEWUSER|NEWPID|NEWNET over a
    /// 32-byte pipe with exit_group(6); the parent's
    /// ep_ok requires rd==32 && clean exit 6. NEWUSER=0 is
    /// the kernel's real answer: the door is designed-open
    /// (unpriv userns creation needs no caps), the guest
    /// vmlinux carries the real userns machinery
    /// (unshare_userns/create_user_ns/max_user_namespaces
    /// in the committed bzImage's kallsyms -- extraction
    /// recorded in the evidence log), and ncb's -EPERM is
    /// causally downstream of nus having created a real
    /// userns (the unmapped-uid context refuses the
    /// privilege-requiring classes in the atomic triple).
    /// inv: the parent's unshare(NEWPID|CLONE_PARENT)
    /// records -22 verbatim -- CLONE_PARENT is not an
    /// unshare flag, the ~known-mask gate fires -EINVAL
    /// before caps on every kernel.
    #[test]
    fn unpriv_bounds_verbatim_and_newuser_real() {
        let init = read_anchor(INIT_C);
        for needle in [
            "w25_setuid(65534) != 0",
            "w25_unshare(W25_CLONE_NEWPID);",
            "w25_unshare(W25_CLONE_NEWNET);",
            "w25_unshare(W25_CLONE_NEWUSER);",
            "w25_unshare(W25_CLONE_NEWUSER | W25_CLONE_NEWPID",
            "w25_exit_group(6);",
            "ep_ok = rd == 32 && exited && xst == 6;",
            "npd_ok = ep_ok && krc[0] < 0;",
            "nnt_ok = ep_ok && krc[1] < 0;",
            "nus_ok = ep_ok && krc[2] <= 0;",
            "ncb_ok = ep_ok && krc[3] <= 0;",
            "w25_unshare(W25_CLONE_NEWPID | W25_CLONE_PARENT)",
            "inv_ok = rc < 0;",
        ] {
            assert!(init.contains(needle), "bounds leg missing {needle:?}");
        }
        // The ordering is load-bearing: the standalone
        // NEWUSER probe runs BEFORE the atomic triple.
        let nus_site = line_idx(&init, "w25_unshare(W25_CLONE_NEWUSER);");
        let ncb_site = line_idx(&init, "w25_unshare(W25_CLONE_NEWUSER | W25_CLONE_NEWPID");
        assert!(nus_site < ncb_site, "child order broken");
        // The carrier records the kernel's answers verbatim.
        let log = read_anchor(LOG);
        assert!(line_at(&log, 42414).contains("npd rc=-1"));
        assert!(line_at(&log, 43317).contains("nnt rc=-1"));
        assert!(line_at(&log, 44199).contains("nus rc=0"));
        assert!(line_at(&log, 45103).contains("ncb rc=-1"));
        assert!(line_at(&log, 46028).contains("inv rc=-22"));
        // The lane records the userns provenance on its
        // claims surfaces (the kallsyms cross-check).
        let doc = read_anchor(LANE_DOC);
        assert!(doc.contains("create_user_ns") || doc.contains("max_user_namespaces"));
    }

    /// (c) Census discipline: the leg carries twelve
    /// `w25un_<stage>` counters, each armed by a
    /// `contains("w25un <stage> ")` needle at BOTH scan
    /// sites (the THR-line arm and the tail-flush mirror),
    /// plus the `[vmm_smoke] w25un done:` census print;
    /// zero fail-exclusion guards are needed because `fail`
    /// sits between prefix and stage -- the needle shape
    /// itself cannot alias.
    #[test]
    fn census_discipline_honest() {
        let leg = read_anchor(LEG_RS);
        for stage in [
            "ini", "nsp", "uns", "dif", "hnm", "sns", "npd", "nnt", "nus", "ncb", "inv", "all",
        ] {
            assert_eq!(
                leg.matches(&format!("contains(\"w25un {stage} \")"))
                    .count(),
                2,
                "census needle w25un {stage} not armed at both sites"
            );
        }
        assert!(leg.contains("[vmm_smoke] w25un done: ini="));
        assert!(!leg.contains("w25un fail"));
        // The census aggregates all twelve counters.
        let done = line_idx(&leg, "w25un done: ini=");
        let tail: String = leg.lines().skip(done).take(40).collect();
        assert!(tail.contains("w25un_all"));
        // The persona's own `all` line is the AND-chain of
        // the eleven stage oks.
        let init = read_anchor(INIT_C);
        assert!(init.contains("&& sns_ok && npd_ok && nnt_ok && nus_ok"));
    }

    /// The persona's syscall wiring rides the lane-local
    /// door: the unshare-uart header declares the verified
    /// x86_64 numbers (uname 63, readlink 89, setuid 105,
    /// sethostname 170, unshare 272, setns 308 -- x86_64
    /// carries NO gethostname nr so the read-back rides
    /// uname's nodename field) plus the CLONE_NEW* bits,
    /// and init.c's stage order matches the carrier's wire
    /// order ini < nsp < uns < dif < hnm < sns < npd < nnt
    /// < nus < ncb < inv < all.
    #[test]
    fn persona_wiring_intact() {
        let uart = read_anchor(UART_H);
        for needle in [
            "W25_SYS_uname        63",
            "W25_SYS_readlink     89",
            "W25_SYS_setuid      105",
            "W25_SYS_sethostname 170",
            "W25_SYS_unshare     272",
            "W25_SYS_setns       308",
            "W25_CLONE_PARENT    0x00008000UL",
            "W25_CLONE_NEWNS     0x00020000UL",
            "W25_CLONE_NEWUTS    0x04000000UL",
            "W25_CLONE_NEWUSER   0x10000000UL",
            "W25_CLONE_NEWPID    0x20000000UL",
            "W25_CLONE_NEWNET    0x40000000UL",
        ] {
            assert!(uart.contains(needle), "uart header missing {needle:?}");
        }
        // The frozen shared door is untouched by the lane.
        let shared = read_anchor(SHARED_UART);
        assert!(shared.contains("w25_sc5"));
        let init = read_anchor(INIT_C);
        let order = [
            line_idx(&init, "w25un \")"),
            line_idx(&init, "un_stage_head(&ln, ini_ok, \"ini\")"),
            line_idx(&init, "un_stage_head(&ln, nsp_ok, \"nsp\")"),
            line_idx(&init, "un_stage_head(&ln, uns_ok, \"uns\")"),
            line_idx(&init, "un_stage_head(&ln, dif_ok, \"dif\")"),
            line_idx(&init, "un_stage_head(&ln, hnm_ok, \"hnm\")"),
            line_idx(&init, "un_stage_head(&ln, sns_ok, \"sns\")"),
            line_idx(&init, "un_stage_head(&ln, npd_ok, \"npd\")"),
            line_idx(&init, "un_stage_head(&ln, nnt_ok, \"nnt\")"),
            line_idx(&init, "un_stage_head(&ln, nus_ok, \"nus\")"),
            line_idx(&init, "un_stage_head(&ln, ncb_ok, \"ncb\")"),
            line_idx(&init, "un_stage_head(&ln, inv_ok, \"inv\")"),
        ];
        for w in order.windows(2) {
            assert!(w[0] < w[1], "persona stage order broken");
        }
    }

    /// Merge scope: the lane side of `e2f08f05c` (diff
    /// {MERGE}^1..{MERGE}) touches exactly the sanctioned
    /// 13 files and carries ZERO bytes under
    /// kernel/src/shared/libveridian -- the frozen
    /// production surfaces are untouched by the lane's
    /// contribution. (The {MERGE}^2..{MERGE} view is the
    /// integration side: other lanes' merges, not this
    /// lane's bytes.)
    #[test]
    fn impl_surface_and_merge_scope() {
        for frozen in ["kernel/src", "shared", "libveridian"] {
            let diff = git_out(&[
                "diff",
                "--name-only",
                &format!("{MERGE}^1..{MERGE}"),
                "--",
                frozen,
            ]);
            assert_eq!(diff.trim(), "", "merge carries bytes under {frozen}");
        }
        let files = git_out(&["diff", "--name-only", &format!("{MERGE}^1..{MERGE}")]);
        let allowed = [
            ".gitignore",
            "TRACK-U-NATIVE-USERLAND.md",
            "docs/tracku/W25_UNSHARE.md",
            "init/src/loader.rs",
            "kernel/logs/solo-integration/w25-unshare.cmd.txt",
            "kernel/logs/w25-unshare/carrier-release.host-smp1-m768.cmd.txt",
            "kernel/logs/w25-unshare/carrier-release.host-smp1-m768.log",
            "kernel/tests/r01a-host/src/lib.rs",
            "kernel/tests/r01a-host/src/r_w25_unshare.rs",
            "tools/linux-guest/pack-w25-unshare-initramfs.sh",
            "tools/linux-guest/src/w25-unshare-init.c",
            "tools/linux-guest/src/w25-unshare-uart.h",
            "vmm_smoke/src/linux_leg.rs",
        ];
        for f in files.lines() {
            assert!(allowed.contains(&f), "merge carries unsanctioned {f}");
        }
        // init/src touched ONLY at loader.rs (the stage_span
        // prov append).
        let init_diff = git_out(&[
            "diff",
            "--name-only",
            &format!("{MERGE}^1..{MERGE}"),
            "--",
            "init",
        ]);
        assert_eq!(init_diff.trim(), "init/src/loader.rs");
    }

    /// stage_span: the committed band 3888..4047 is 159
    /// slots and the merged FEATURED union ELF measures
    /// demand 159 -- this review rebuilt it byte-identical
    /// (sha256 149fc412..db8e92f4; 117+14+11 PT_LOAD + 16
    /// stack + DDENV). The w25-unshare prov entry is
    /// verbatim-appended at the END of the mega-line's
    /// oldest-first chain (nothing follows it but `*/`).
    #[test]
    fn stage_span_band_holds() {
        let loader = read_anchor(LOADER_RS);
        assert_eq!(live_stage_span_limit(&loader), "4096"); /* heal (w25-heal-mechanical, AMBIENT_RED L1469): limit: 4047->limit: 4096, band 3888..4047 HELD inside fence headroom 4047..4096->band 3840..4096 HELD inside fence headroom 4047..4096, quot -- armed literal superseded by the live 3840..4096 repartition */
        assert!(loader.contains("base: 3840"));
        let row = loader
            .lines()
            .find(|l| l.contains("limit: 4096"))
            .expect("stage_span row");
        // The w25-unshare prov entry records the real
        // measure and sits at the END of the chain.
        assert!(row.contains("Re-aim (w25-unshare, FEATURED re-measure)"));
        assert!(row.contains("142 PT_LOAD pages (117+14+11) = demand 159"));
        assert!(row.contains("band 3840..4096 HELD inside fence headroom 4047..4096"));
        let tail = row
            .split("Re-aim (w25-unshare, FEATURED re-measure)")
            .nth(1)
            .expect("w25un prov entry");
        // Oldest-first chain: no later Re-aim entry may
        // follow this lane's inside the same row.
        assert!(
            !tail.contains("Re-aim ("),
            "prov chain broken: an entry follows w25-unshare's"
        );
        assert!(tail.trim_end().ends_with("*/"));
    }

    /// The lane's own bookkeeping is intact: the TRACK-U
    /// `| w25-unshare |` row is the file's last table row;
    /// lib.rs carries the sorted MODS entry, the
    /// pair-adjacent ROWS entry, and the END decl; the
    /// .gitignore negation pair for the carrier dir is a
    /// singleton; the lane doc exists with the claimed
    /// verdict + census fields; the impl's nine pins exist.
    #[test]
    fn lane_bookkeeping_intact() {
        let ledger = read_anchor(TRACKER);
        let rows: Vec<&str> = ledger
            .lines()
            .filter(|l| l.trim_start().starts_with("| w25-unshare |"))
            .collect();
        assert_eq!(rows.len(), 1, "TRACK-U impl row not singleton");
        let last_row = ledger
            .lines()
            .rev()
            .find(|l| l.trim_start().starts_with('|'))
            .expect("no table rows in TRACK-U");
        assert!(
            last_row.trim_start().starts_with("| w25-unshare |")
                || last_row.trim_start().starts_with("| w25-unshare-rev |"),
            "TRACK-U impl row must be the ledger's last row \
             (or followed only by this review's own row)"
        );
        let lib = read_anchor(LIB_RS);
        // Sorted MODS: r_rev_w25_unix_socket < mine <
        // r_rev_w25_vcpu_inject; impl entry r_w25_unshare
        // after r_w25_unix_socket.
        let prev = line_idx(&lib, "\"r_rev_w25_unix_socket\"");
        let mine = line_idx(&lib, "\"r_rev_w25_unshare\"");
        let next = line_idx(&lib, "\"r_rev_w25_vcpu_inject\"");
        assert!(prev < mine && mine < next, "MODS insert not sorted");
        let impl_mod = line_idx(&lib, "\"r_w25_unshare\"");
        let ux_impl = line_idx(&lib, "\"r_w25_unix_socket\"");
        let vc_impl = line_idx(&lib, "\"r_w25_vcpu_inject\"");
        assert!(
            ux_impl < impl_mod && impl_mod < vc_impl,
            "impl MODS insert not sorted"
        );
        // Pair-adjacent ROWS: | w25-unshare | then
        // | w25-unshare-rev | then | w25-vcpu-inject |.
        let impl_row = line_idx(&lib, "\"| w25-unshare |\"");
        let rev_row = line_idx(&lib, "\"| w25-unshare-rev |\"");
        let vc_row = line_idx(&lib, "\"| w25-vcpu-inject |\"");
        assert!(
            impl_row < rev_row && rev_row < vc_row,
            "ROWS insert not pair-adjacent"
        );
        // END decl admits this review's mod last (or the
        // successor hatch carries it).
        let last_mod = lib
            .lines()
            .rev()
            .find(|l| l.trim_start().starts_with("pub mod "))
            .expect("no pub mod in lib.rs");
        assert!(
            last_mod.trim() == "pub mod r_rev_w25_unshare;" || successor_admits(last_mod.trim()),
            "r_rev_w25_unshare must be the lib.rs END decl or a successor"
        );
        // The carrier's gitignore negation pair is a
        // singleton pair.
        let gi = read_anchor(GITIGNORE);
        assert_eq!(gi.matches("!kernel/logs/w25-unshare/**/*.log").count(), 1);
        assert_eq!(gi.matches("!kernel/logs/w25-unshare/**/*.txt").count(), 1);
        // The lane doc + impl pin module exist with the
        // claimed fields.
        let doc = read_anchor(LANE_DOC);
        for needle in [
            "w25un done: ini=",
            "all=1",
            "eec016101e4518e070bb7a148078a305d02bfa3c9c1a2ee8a",
            "de68c00fc48cd2c",
            "CLONE_NEWNS",
            "CLONE_NEWUTS",
        ] {
            assert!(doc.contains(needle), "lane doc missing {needle:?}");
        }
        let pins = read_anchor(IMPL_PIN);
        for needle in [
            "machinery_intact_at_tip",
            "guest_init_wired",
            "carrier_log_unshare_proof",
            "census_honest",
            "stage_span_reaimed",
            "docs_hold_mechanism",
            "sidecar_holds_invocation",
            "lane_bookkeeping",
            "scope_zero_frozen_bytes",
        ] {
            assert!(pins.contains(needle), "impl pin missing {needle}");
        }
        // The sidecar holds the carrier invocation.
        let cmd = read_anchor(LANE_SIDECAR);
        assert!(cmd.contains("carrier-release.host-smp1-m768.log"));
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
        let last_mod = lib
            .lines()
            .rev()
            .find(|l| l.trim_start().starts_with("pub mod "))
            .expect("no pub mod in lib.rs");
        assert!(
            last_mod.trim() == "pub mod r_rev_w25_unshare;" || successor_admits(last_mod.trim()),
            "r_rev_w25_unshare must be the lib.rs END decl or a successor"
        );
        assert!(lib.contains("\"r_rev_w25_unshare\""));
        assert!(lib.contains("\"| w25-unshare-rev |\""));
        // TRACK-U singleton rev row after the impl row.
        let tracker = read_anchor(TRACKER);
        let rows: Vec<&str> = tracker
            .lines()
            .filter(|l| l.trim_start().starts_with("| w25-unshare-rev |"))
            .collect();
        assert_eq!(rows.len(), 1, "rev row not singleton");
        let rev_pos = tracker.find("| w25-unshare-rev |").unwrap();
        let impl_pos = tracker.find("| w25-unshare |").unwrap();
        assert!(rev_pos > impl_pos, "rev row must follow the impl row");
        // gitignore negations for the evidence dir.
        let gi = read_anchor(GITIGNORE);
        assert!(
            gi.contains("!kernel/logs/rev-w25-unshare/**/*.log"),
            "gitignore missing .log negation"
        );
        assert!(
            gi.contains("!kernel/logs/rev-w25-unshare/**/*.txt"),
            "gitignore missing .txt negation"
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
        // The review doc names the verdict + both F-ids.
        let doc = read_anchor(REVIEW_DOC);
        for needle in ["REVISE", "F-W25UN-REV-1", "F-W25UN-REV-2"] {
            assert!(doc.contains(needle), "review doc missing {needle}");
        }
    }

    // --- B. defect pins: assert the FIXED states.
    //        Expected-red until corr lands.

    /// F-W25UN-REV-1 (n): three claims surfaces record the
    /// carrier as "93,730 lines" -- `docs/tracku/
    /// W25_UNSHARE.md` ("(93,730 lines;"), the lane sidecar
    /// `kernel/logs/solo-integration/w25-unshare.cmd.txt`
    /// ("lines: 93,730"), and the TRACK-U `| w25-unshare |`
    /// row ("93,730 lines") -- but the committed carrier
    /// is 93,728 lines (wc -l; the sidecar's own census
    /// citation is :93720 with the file ending :93728).
    /// The count is falsified by two on every surface that
    /// records it. Same class as the merged precedent
    /// F-W25RL-REV-5. FIXED: every surface records the
    /// true 93,728.
    #[test]
    fn defect_n_w25un_rev1_carrier_line_count() {
        for surface in [LANE_DOC, LANE_SIDECAR] {
            let txt = read_anchor(surface);
            assert!(
                !txt.contains("93,730"),
                "{surface} still records the falsified 93,730 line count"
            );
            assert!(
                txt.contains("93,728"),
                "{surface} must record the true 93,728 carrier line count"
            );
        }
        let tracker = read_anchor(TRACKER);
        let row = tracker
            .lines()
            .find(|l| l.trim_start().starts_with("| w25-unshare |"))
            .expect("TRACK-U impl row");
        assert!(
            !row.contains("93,730"),
            "TRACK-U impl row still records the falsified 93,730"
        );
        assert!(
            row.contains("93,728"),
            "TRACK-U impl row must record the true 93,728"
        );
    }

    /// F-W25UN-REV-2 (n): the pack script's header comment
    /// describes the parent's invalid combo as
    /// `unshare(CLONE_NEWPID|CLONE_THREAD)` -- but the code
    /// it packs sends CLONE_NEWPID|CLONE_PARENT, and the
    /// lane's own w25-unshare-uart.h explains at length why
    /// THREAD is NOT the version-invariant refusal
    /// (NEWPID|THREAD can answer 0 under caps on 6.x; the
    /// ~known-mask gate that fires -EINVAL is what
    /// CLONE_PARENT exercises). The comment names the flag
    /// the lane explicitly rejected. FIXED: the pack
    /// header names CLONE_PARENT.
    #[test]
    fn defect_n_w25un_rev2_pack_names_thread() {
        let pack = read_anchor(PACK_SH);
        assert!(
            !pack.contains("CLONE_NEWPID|CLONE_THREAD"),
            "pack header still names the wrong CLONE_THREAD combo"
        );
        assert!(
            pack.contains("CLONE_NEWPID|CLONE_PARENT"),
            "pack header must name the CLONE_PARENT combo the code sends"
        );
        // Re-anchor: the code it packs does send
        // CLONE_PARENT (the assertion the fix must preserve).
        let init = read_anchor(INIT_C);
        assert!(init.contains("W25_CLONE_NEWPID | W25_CLONE_PARENT"));
    }
}
