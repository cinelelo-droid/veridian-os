//! Lane `rev-w23-post-userspace`: the hostile independent
//! review of `w23-post-userspace` (impl `a9c96dcd3`, merged
//! into `wave1/integration` at `d7f7f2432`). Verdict:
//! **REVISE** -- 0 critical / 0 major / 3 minor / 3 notes.
//! Review doc `docs/reviews/REVIEW-W23-POST-USERSPACE.md`;
//! evidence `kernel/logs/rev-w23-post-userspace/`.
//!
//! Green re-derivation pins cover the claims that held up:
//! the 8192 bound decomposes exactly as 926 boot-1
//! kernel-rip tail + 7266 boot-2 bring-up kernel-rip exits on
//! the committed w23-second-pass carrier (the streak counts
//! kernel-rip exits only: `w15_kernel_hi` is cleared solely
//! by the commit reset, so the 18 post-commit decompressor
//! low-rip exits neither count nor reset it); the root cause
//! (the w17r commit block never re-armed `w15_first_user_rip`
//! and census cousins) is verbatim in the merged
//! linux_leg.rs, fix included; the adjudicated corollary --
//! boot-2 NEVER reached userspace (one `w15 userspace` print
//! total, all 9 `w18 new nr=` sightings @exit<=20222 <
//! commit @20611, `stage=console`, the `nr=169` parked frame
//! is boot-1's in-flight sys_reboot with the -ENOSYS entry
//! stamp `ax=0xffffffffffffffda`, `user_exits=5054` all in
//! the init band) -- falsifies the second-pass doc's "real
//! userspace" claim; the tip carrier's pre-commit
//! serial-feed/blk-pacing stall is verified verbatim and
//! provably not this lane's diff; and the merge authored
//! zero kernel/src/shared/init/tools bytes.
//!
//! Six `defect_*` pins assert the corrected states and stay
//! expected-red until a corr lane heals them:
//!
//! - `defect_m_w23pu_rev1_rerun_outcome_claims` -- three
//!   committed surfaces (TRACK-U row, lib.rs END-decl
//!   comment, .gitignore comment) describe a re-run that
//!   reached boot-2's own `w15 userspace` crossing, a gen=2
//!   commit, and a cap-honest terminal bound; the committed
//!   AFTER log has resets=0/gen=0, one crossing print total
//!   (boot-1's), zero bound prints, and a poweroff at
//!   exits=17250. The row also miscounts "4 tests" (5
//!   exist). FIXED: all three surfaces name the committed
//!   outcome and the count is corrected.
//! - `defect_m_w23pu_rev2_streak_arithmetic` -- the doc's
//!   "945" tail anchor is mislabeled (its stated
//!   Restarting-flush->banner window measures 846, not 945;
//!   945 is all-exits [last CPL3 exit, banner] and includes
//!   19 exits the streak cannot count) and the sidecar's
//!   "the bound fired at 945+7266=8211 >= 8192" is
//!   impossible (the counter prints exactly 8192). FIXED:
//!   the surfaces name the kernel-rip-only currency
//!   (926+7266=8192) and the impossible sum is gone.
//! - `defect_m_w23pu_rev3_second_pass_ledger` -- the
//!   falsified "real userspace" / "re-executed reboot -f"
//!   claim stands uncorrected in W23_SECOND_PASS.md (and was
//!   endorsed by its own review's C-3). FIXED: the doc names
//!   the nr=169 frame boot-1 in-flight residue.
//! - `defect_n_w23pu_rev4_second_run_uncommitted` -- "two
//!   runs ... exits=17252 / 17250" but only the 17250 run is
//!   committed (sha256 matches the .cmd.txt record).
//!   FIXED: the surfaces name the committed run alone.
//! - `defect_n_w23pu_rev5_running_task_label` -- "running
//!   task comm=swapper" overstates the census (task-list
//!   head is comm=swapper/0, every task oncpu=0, no running
//!   marker exists). FIXED: the doc names the printed
//!   fields.
//! - `defect_n_w23pu_rev6_delivery_count` -- "1266
//!   deliveries, mostly lapic due" mismatches the census
//!   (wake_deliveries=4; the 1266 are HLT exits / park-poll
//!   cycles). FIXED: the line names park-poll cycles.

#[cfg(test)]
mod tests {
    use crate::source_pins::{read_anchor, repo_root};
    use crate::successor_admits;
    use std::process::Command;

    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const BEFORE: &str = "kernel/logs/w23-second-pass/carrier-release.host-smp1-m768.log";
    const AFTER: &str = "kernel/logs/w23-post-userspace/carrier-release.host-smp1-m768.log";
    const AFTER_CMD: &str = "kernel/logs/w23-post-userspace/carrier-release.host-smp1-m768.cmd.txt";
    const LANE_DOC: &str = "docs/tracku/W23_POST_USERSPACE.md";
    const LANE_SIDECAR: &str = "kernel/logs/solo-integration/w23-post-userspace.cmd.txt";
    const IMPL_PIN: &str = "kernel/tests/r01a-host/src/r_w23_post_userspace.rs";
    const SP_DOC: &str = "docs/tracku/W23_SECOND_PASS.md";
    const REVIEW_DOC: &str = "docs/reviews/REVIEW-W23-POST-USERSPACE.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/rev-w23-post-userspace.cmd.txt";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";
    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_rev_w23_post_userspace.rs";

    const KERNEL_HI: u64 = 0xffff_8000_0000_0000;

    /// hex value after `key` (e.g. "reason=0x") on a line.
    fn hex_field(line: &str, key: &str) -> Option<u64> {
        let at = line.find(key)? + key.len();
        let digits: String = line[at..]
            .chars()
            .take_while(|c| c.is_ascii_hexdigit())
            .collect();
        u64::from_str_radix(&digits, 16).ok()
    }

    /// The BEFORE carrier's VM-exit census: (line, reason, rip)
    /// plus the anchor lines the claims are stated against.
    struct Census {
        exits: Vec<(usize, u64, u64)>,
        restart_flush: usize,
        commit: usize,
        banner2: usize,
        bound: usize,
        last_precommit_low: usize,
    }

    fn census_before() -> Census {
        let log = read_anchor(BEFORE);
        let mut exits = Vec::new();
        let (mut restart_flush, mut commit, mut banner2, mut bound) = (0, 0, 0, 0);
        for (i, l) in log.lines().enumerate() {
            let ln = i + 1;
            if l.contains("reboot: Restarting system") {
                restart_flush = ln;
            }
            if l.contains("w17r reset commit n=1") {
                commit = ln;
            }
            if commit != 0 && banner2 == 0 && l.contains("Linux version 7.1.13") {
                banner2 = ln;
            }
            if l.contains("w15 post-userspace bound") {
                bound = ln;
            }
            if l.contains("VM-exit reason=") {
                let reason = hex_field(l, "reason=0x").expect("exit reason");
                let rip = hex_field(l, "rip=0x").expect("exit rip");
                exits.push((ln, reason, rip));
            }
        }
        assert!(commit != 0 && banner2 != 0 && bound != 0, "anchors missing");
        let last_precommit_low = exits
            .iter()
            .filter(|(ln, _, rip)| *ln < commit && *rip < KERNEL_HI)
            .map(|(ln, _, _)| *ln)
            .last()
            .expect("no pre-commit low-rip exit");
        Census {
            exits,
            restart_flush,
            commit,
            banner2,
            bound,
            last_precommit_low,
        }
    }

    /// A char-boundary-safe window: the `span` bytes ending at
    /// byte offset `end` (aligned upward to a boundary).
    fn window_before(s: &str, end: usize, span: usize) -> &str {
        let mut start = end.saturating_sub(span);
        while start > 0 && !s.is_char_boundary(start) {
            start += 1;
        }
        &s[start..end]
    }

    fn kernel_exits_between(c: &Census, lo: usize, hi: usize) -> usize {
        c.exits
            .iter()
            .filter(|(ln, _, rip)| *ln > lo && *ln <= hi && *rip >= KERNEL_HI)
            .count()
    }

    fn exits_between(c: &Census, lo: usize, hi: usize) -> usize {
        c.exits
            .iter()
            .filter(|(ln, _, _)| *ln > lo && *ln <= hi)
            .count()
    }

    /// The 8192-exit decomposition re-derives EXACTLY: the
    /// streak counts kernel-rip exits only (w15_kernel_hi is
    /// cleared solely at the commit reset, so the 18
    /// post-commit decompressor low-rip exits neither count
    /// nor reset). Kernel-rip exits in (last pre-commit CPL3
    /// exit, bound print] = 926 tail + 7266 boot-2 = 8192.
    #[test]
    fn bound_decomposition_rederives_exact() {
        let c = census_before();
        // anchors land where the lane claims
        assert_eq!(c.commit, 122532, "commit print moved");
        assert_eq!(c.banner2, 125376, "second banner moved");
        assert_eq!(c.bound, 163253, "bound print moved");
        assert_eq!(c.restart_flush, 121062, "restart flush moved");
        assert_eq!(c.last_precommit_low, 120560, "last CPL3 exit moved");
        // the streak, exact
        let tail = kernel_exits_between(&c, c.last_precommit_low, c.banner2);
        let boot2 = kernel_exits_between(&c, c.banner2, c.bound);
        assert_eq!(tail, 926, "tail kernel-rip exits drifted");
        assert_eq!(boot2, 7266, "boot-2 kernel-rip exits drifted");
        assert_eq!(tail + boot2, 8192, "streak total != 8192");
        // post-commit decompressor low-rip exits are skipped by
        // the streak (kernel_hi cleared at commit): 18 of them,
        // inside neither figure.
        let post_commit_low = c
            .exits
            .iter()
            .filter(|(ln, _, rip)| *ln > c.commit && *ln < c.banner2 && *rip < KERNEL_HI)
            .count();
        assert_eq!(post_commit_low, 18, "decompressor exit count drifted");
        // the all-exit window [last CPL3, banner] = the doc's 945
        assert_eq!(
            exits_between(&c, c.last_precommit_low - 1, c.banner2),
            945,
            "all-exit tail window drifted"
        );
        // boot-2 reason buckets, byte-exact
        let mut io = 0;
        let mut wrmsr = 0;
        let mut hlt = 0;
        let mut ept = 0;
        let mut cpuid = 0;
        let mut rdmsr = 0;
        let mut exc = 0;
        for (ln, reason, _) in &c.exits {
            if *ln > c.banner2 && *ln <= c.bound {
                match reason {
                    0x1e => io += 1,
                    0x20 => wrmsr += 1,
                    0x0c => hlt += 1,
                    0x30 => ept += 1,
                    0x0a => cpuid += 1,
                    0x1f => rdmsr += 1,
                    0x00 => exc += 1,
                    _ => panic!("unbucketed boot-2 reason {reason:#x}"),
                }
            }
        }
        assert_eq!(
            (io, wrmsr, hlt, ept, cpuid, rdmsr, exc),
            (4242, 1393, 1266, 236, 103, 24, 2),
            "boot-2 reason buckets drifted"
        );
        // I/O sub-buckets: earlycon 2353, PCI cfg 1670, RTC 72,
        // virtio 37 -- decoded from qual's port field.
        let log = read_anchor(BEFORE);
        let mut port_count = std::collections::HashMap::new();
        for (i, l) in log.lines().enumerate() {
            let ln = i + 1;
            if ln > c.banner2 && ln <= c.bound && l.contains("VM-exit reason=0x1e") {
                let qual = hex_field(l, "qual=0x").expect("io qual");
                *port_count.entry(qual >> 16).or_insert(0u64) += 1;
            }
        }
        let sum = |ports: &[u64]| -> u64 {
            ports
                .iter()
                .map(|p| port_count.get(p).copied().unwrap_or(0))
                .sum()
        };
        assert_eq!(sum(&[0x3f8, 0x3fd, 0x3f9, 0x3fc]), 2353, "earlycon");
        assert_eq!(sum(&[0xcf8, 0xcfc, 0xcfe, 0xcfd, 0xcff]), 1670, "pci cfg");
        assert_eq!(sum(&[0x70, 0x71]), 72, "rtc");
        assert_eq!(sum(&[0x1814, 0x1014, 0x1816, 0x1016]), 37, "virtio");
    }

    /// Root cause + fix, verbatim in the merged source: the
    /// commit-reset block clears the sibling latches and now
    /// re-arms the six w15 frontier fields plus the seven w18
    /// table members, inside the commit arm; the streak arm is
    /// unchanged (>=8192, crossing-gated on first_user_rip); the
    /// USERSPACE stage gate requires a post-commit CPL3 exit.
    #[test]
    fn stale_latch_rearm_source_audit() {
        let leg = read_anchor(LEG_RS);
        let starve = leg.find("w17r_starve_n = 0;").expect("sibling reset");
        let script = leg.find("w17r_script_off = 0;").expect("script re-feed");
        assert!(starve < script, "commit arm order drifted");
        let window = &leg[starve..script];
        for needle in [
            "w15_first_user_rip = u64::MAX;",
            "w15_first_user_exit = 0;",
            "w15_last_user_rip = 0;",
            "w15_post_streak = 0;",
            "w15_exc_dumped = false;",
            "w15_exc_lines = 0;",
            "w18.samples = 0;",
            "w18.slot_n = 0;",
            "w18.slot_ovf = 0;",
            "w18.nr_seen = [0; 512];",
            "w18.nr_done = [0; 512];",
            "w18.nr_err = [0; 512];",
            "w18.first_ret = [u64::MAX; 4];",
        ] {
            assert!(window.contains(needle), "commit re-arm lost {needle}");
        }
        // kernel_hi is cleared ONLY at the commit reset -- the
        // low-rip else-arm resets the streak but never clears it,
        // which is why post-commit decompressor low-rip exits are
        // skipped entirely (the C-1 window math). The only other
        // `w15_kernel_hi = false;` is the `let mut` declaration.
        let clears = leg.matches("w15_kernel_hi = false;").count()
            - leg.matches("let mut w15_kernel_hi = false;").count();
        assert_eq!(clears, 1, "a second kernel_hi clear appeared");
        // the bound's armature, unchanged
        for needle in [
            "w15_post_streak += 1;",
            "w15_post_streak >= 8192",
            "[vmm_smoke] w15 post-userspace bound: ",
            "if w15_first_user_rip == u64::MAX {",
            "[vmm_smoke] w15 userspace: rip=",
            "w15_post_streak = 0;",
        ] {
            assert!(leg.contains(needle), "bound armature lost {needle}");
        }
        // the USERSPACE stage needs a post-commit CPL3 exit
        // (cs RPL==3) -- the console stage never reaches it.
        for needle in [
            "if w19sb_saw_hi && w15_rip < 0x8000_0000 {",
            "if cs_sel & 3 == 3 && w19sb_stage < W19SB_USERSPACE {",
        ] {
            assert!(leg.contains(needle), "stage gate lost {needle}");
        }
    }

    /// The adjudicated corollary: boot-2 never reached
    /// userspace on the committed BEFORE carrier -- all five
    /// points verbatim.
    #[test]
    fn corollary_boot2_never_userspace() {
        let log = read_anchor(BEFORE);
        let find = |n: &str| log.matches(n).count();
        // (1) one crossing print total, boot-1's
        assert_eq!(find("[vmm_smoke] w15 userspace: rip="), 1);
        assert!(find("w15 userspace: rip=0x40216f @exit=6073") >= 1);
        // (2) all 9 w18 new-nr sightings are pre-commit
        // (@exit <= 20222 < 20611)
        let mut sightings = Vec::new();
        for l in log.lines() {
            if l.contains("w18 new nr=") {
                let at = l.find("@exit=").expect("sighting exit tag") + 6;
                let digits: String = l[at..].chars().take_while(|c| c.is_ascii_digit()).collect();
                sightings.push(digits.parse::<u64>().expect("sighting number"));
            }
        }
        assert_eq!(sightings.len(), 9, "sighting count drifted");
        assert!(
            sightings.iter().all(|e| *e <= 20222),
            "post-commit w18 sighting exists: {sightings:?}"
        );
        assert!(log.contains("w17r reset commit n=1 @exits=20611"));
        // (3) stage=console: the USERSPACE stage's required
        // post-commit CPL3 exit was never sampled
        assert!(find("w19sb done: resets=1 stage=console exits=28431") >= 1);
        // (4) the parked nr=169 frame is boot-1's in-flight
        // sys_reboot: MAGIC1/MAGIC2/CMD verbatim, -ENOSYS entry
        // stamp, seen=1 done=0, printed live off a stale slot
        assert!(find("w18 live nr=169 ip=0x4837a0 di=0xfffffffffee1dead si=0x28121969 dx=0x1234567 ax=0xffffffffffffffda hits=384") >= 1);
        assert!(find("w18 nr=169 seen=1 done=0 err=0") >= 1);
        assert!(find("w18 new nr=169 ip=0x4837a0 di=0xfffffffffee1dead si=0x28121969 dx=0x1234567 r10=0x0 @exit=20222") >= 1);
        // (5) every CPL3 exit sits in boot-1's init band and
        // boot-2 produced zero low-rip exits at all
        assert!(find("user_exits=5054 init_exits=5054") >= 1);
        let c = census_before();
        let post_banner_low = c
            .exits
            .iter()
            .filter(|(ln, _, rip)| *ln > c.banner2 && *rip < KERNEL_HI)
            .count();
        assert_eq!(post_banner_low, 0, "boot-2 produced a low-rip exit");
        // bound line verbatim + dead pid1 frame + kernel-thread
        // task table
        assert!(find("w15 post-userspace bound: 8192 kernel exits, last user rip=0x49d890") >= 1);
        assert!(find("w16 pid1 ptregs cs=0x1f0f ip=0x0 usp=0x0") >= 1);
        assert!(find("w16 task pid=1 comm=0x2f726570706177730x30") >= 1);
        // the nr=169 print the prior review cited as post-reset
        // (:120567) PRECEDES the commit print (:122532) -- the
        // ordering alone already falsified "boot-2 userspace"
        let nr169_new = log.find("w18 new nr=169").expect("nr=169 sighting");
        let commit_pos = log.find("w17r reset commit n=1").expect("commit print");
        assert!(nr169_new < commit_pos, "nr=169 print order drifted");
    }

    /// The BEFORE carrier predates the w23-irq-storm merge --
    /// zero w23 census lines and live vec30 fabrications; the
    /// tip carrier carries the fix (vec30=0, masked drops).
    #[test]
    fn pre_irq_storm_before_signature() {
        let before = read_anchor(BEFORE);
        assert_eq!(before.matches("w23 done:").count(), 0);
        assert!(before.contains("vec30=43"));
        assert!(
            before.matches("No irq handler for 0.48").count() >= 10,
            "0.48 storm count drifted"
        );
        let after = read_anchor(AFTER);
        assert!(after.contains("w23 done: vec30=0"), "vec30 census lost");
        assert!(after.contains("mdrop=53"), "masked-drop census lost");
        assert!(
            after.contains("vec30=0 defer=0 entered="),
            "intx vec30 lost"
        );
    }

    /// The AFTER log (tip carrier): the run never reaches the
    /// w17r door -- the serial-feed/blk-pacing stall freezes
    /// the w20 script at 28/52, the dd pipeline starves
    /// (chains=2, wsec=0, one late svc), the reboot driver
    /// never queues, and the guest powers off at exits=17250.
    /// The bound never fires; the log's sha256 matches the
    /// committed .cmd.txt record.
    #[test]
    fn after_log_stall_signature() {
        let log = read_anchor(AFTER);
        let find = |n: &str| log.matches(n).count();
        assert_eq!(find("[vmm_smoke] w15 userspace: rip="), 1);
        assert_eq!(find("w15 post-userspace bound"), 0);
        assert!(find("w19sb done: resets=0 stage=none exits=17250") >= 1);
        assert!(find("w17r done: reqs=0 kbd=0 cf9=0 triple=0 commit=0 defer=0 refused=0 gen=0 pending=0 script=0/90") >= 1);
        assert!(find("w20 done: scq=28 script=28/52") >= 1);
        assert!(find("chains=2") >= 1, "degraded-chain census lost");
        assert!(find("w14 done: q_live=1") >= 1 && find("wsec=0") >= 1);
        assert!(find("w11 svc type=0 sector=0x0 bytes=16384") >= 1);
        assert!(find("w16 task pid=55 comm=0x6464") >= 1);
        assert!(find("st=0x102") >= 1, "io_schedule state lost");
        assert!(find("w4 run done: exits=17250") >= 1);
        // sha256 of the committed log matches the .cmd.txt record
        let cmd = read_anchor(AFTER_CMD);
        let recorded = cmd
            .lines()
            .find(|l| l.starts_with("iter1_log_sha256="))
            .and_then(|l| l.strip_prefix("iter1_log_sha256="))
            .expect("iter1 sha256 record");
        let out = Command::new("sha256sum")
            .arg(repo_root().join(AFTER))
            .output()
            .expect("sha256sum runs");
        let got = String::from_utf8_lossy(&out.stdout);
        assert!(
            got.starts_with(recorded),
            "AFTER log sha256 mismatch vs .cmd.txt: {got}"
        );
    }

    /// The impl authored zero kernel/src/shared/init/tools
    /// bytes; this review lane authors zero production bytes
    /// (kernel/src, shared, init, vmm_smoke/src, tools) vs the
    /// merge tip.
    #[test]
    fn zero_production_bytes() {
        // first-parent walk: only commits this lane authored,
        // robust to later wave1/integration merges landing in
        // the branch (their commits live on the second parent).
        let out = Command::new("git")
            .args([
                "log",
                "--first-parent",
                "--no-merges",
                "--name-only",
                "--format=",
                "d7f7f2432..HEAD",
                "--",
                "kernel/src",
                "shared",
                "init",
                "vmm_smoke/src",
                "tools",
            ])
            .current_dir(repo_root())
            .output()
            .expect("git diff runs");
        let names = String::from_utf8_lossy(&out.stdout);
        assert!(
            names.trim().is_empty(),
            "rev lane authored production bytes: {names}"
        );
        let out2 = Command::new("git")
            .args([
                "diff",
                "--name-only",
                "a9c96dcd3^..a9c96dcd3",
                "--",
                "kernel/src",
                "shared",
                "init",
                "tools",
            ])
            .current_dir(repo_root())
            .output()
            .expect("git diff runs");
        let impl_names = String::from_utf8_lossy(&out2.stdout);
        assert!(
            impl_names.trim().is_empty(),
            "impl lane touched kernel/src/shared/init/tools: {impl_names}"
        );
    }

    /// lib.rs decl-set completeness: every `pub mod r_` decl at
    /// the pre-merge base `fb74ae0a5` is still declared at HEAD,
    /// and the impl decl is present.
    #[test]
    fn lib_rs_decl_set_complete_vs_base() {
        let out = Command::new("git")
            .args(["show", "fb74ae0a5:kernel/tests/r01a-host/src/lib.rs"])
            .current_dir(repo_root())
            .output()
            .expect("git show base lib.rs");
        let base = String::from_utf8_lossy(&out.stdout);
        let head = read_anchor(LIB_RS);
        let base_decls: Vec<&str> = base
            .lines()
            .map(str::trim)
            .filter(|l| l.starts_with("pub mod r_"))
            .collect();
        assert!(
            base_decls.len() > 600,
            "base decl census implausible: {}",
            base_decls.len()
        );
        for d in &base_decls {
            assert!(
                head.lines().map(str::trim).any(|l| l == *d),
                "pre-existing decl lost at tip: {d}"
            );
        }
        assert!(head.contains("pub mod r_w23_post_userspace;"));
    }

    /// Sorted MODS/ROWS admits for the impl lane and this lane.
    #[test]
    fn sorted_admit_positions() {
        let lib = read_anchor(LIB_RS);
        // impl lane admits (unchanged from the merge)
        let a = lib.find("\"r_w23_irq_storm\"").expect("MODS neighbor");
        let m = lib.find("\"r_w23_post_userspace\"").expect("impl MODS");
        let b = lib.find("\"r_w23_second_pass\"").expect("MODS neighbor");
        assert!(a < m && m < b, "impl MODS admit unsorted");
        let ra = lib
            .find("\"| w23-irq-storm-rev |\"")
            .expect("ROWS neighbor");
        let rm = lib.find("\"| w23-post-userspace |\"").expect("impl ROWS");
        let rb = lib.find("\"| w23-second-pass |\"").expect("ROWS neighbor");
        assert!(ra < rm && rm < rb, "impl ROWS admit unsorted");
        // this lane's admits
        let ma = lib
            .find("\"r_rev_w23_irq_storm\"")
            .expect("rev MODS neighbor");
        let mm = lib
            .find("\"r_rev_w23_post_userspace\"")
            .expect("rev MODS admit");
        let mb = lib
            .find("\"r_rev_w23_second_pass\"")
            .expect("rev MODS neighbor");
        assert!(ma < mm && mm < mb, "rev MODS admit unsorted");
        let rra = lib
            .find("\"| w23-post-userspace |\"")
            .expect("rev ROWS neighbor");
        let rrm = lib
            .find("\"| w23-post-userspace-rev |\"")
            .expect("rev ROWS admit");
        assert!(rra < rrm, "rev ROWS admit not pair-adjacent");
    }

    /// Rev-lane bookkeeping: review doc, evidence slices,
    /// source audit, suite-diff, sidecar, TRACK-U END row,
    /// lib.rs x3 admits, .gitignore negation, US-ASCII authored
    /// bytes.
    #[test]
    fn rev_lane_bookkeeping() {
        for path in [
            REVIEW_DOC,
            "kernel/logs/rev-w23-post-userspace/evidence-slices.log",
            "kernel/logs/rev-w23-post-userspace/source-audit.log",
            "kernel/logs/rev-w23-post-userspace/suite-failed-diff.txt",
            SIDECAR,
            LANE_DOC,
            LANE_SIDECAR,
            BEFORE,
            AFTER,
            IMPL_PIN,
        ] {
            assert!(
                repo_root().join(path).exists(),
                "missing deliverable {path}"
            );
        }
        let lib = read_anchor(LIB_RS);
        assert!(lib.contains("\"r_rev_w23_post_userspace\""));
        assert!(lib.contains("| w23-post-userspace-rev |"));
        let tracker = read_anchor(TRACKER);
        assert!(tracker.contains("w23-post-userspace-rev"));
        let gi = read_anchor(GITIGNORE);
        assert!(
            gi.contains("!kernel/logs/rev-w23-post-userspace/"),
            ".gitignore missing rev log negation"
        );
        assert!(successor_admits("pub mod r_rev_w23_post_userspace;"));
        assert!(successor_admits("| w23-post-userspace-rev |"));
        assert!(read_anchor(SELF_RS).is_ascii(), "pin file US-ASCII");
        assert!(read_anchor(REVIEW_DOC).is_ascii(), "review doc US-ASCII");
    }

    /// F-W23PU-REV-1 (m): three committed surfaces describe a
    /// re-run outcome the committed AFTER log contradicts --
    /// TRACK-U row ("the re-run shows boot-2's own `w15
    /// userspace` crossing and the cap-honest terminal bound"),
    /// lib.rs END-decl comment ("boot-2 then reaches its own
    /// userspace crossing and the run ends at the w17r cap's
    /// honest shutdown"), .gitignore comment ("the committed
    /// carrier log records the re-armed run: boot-2's own
    /// userspace crossing, the gen=2 commit, and the
    /// shutdown-at-cap terminal census"). The committed log
    /// records resets=0, gen=0, one crossing print (boot-1's
    /// @exit=5394), zero bound prints, poweroff at exits=17250.
    /// The row also miscounts "4 tests" (the pin file has 5).
    /// FIXED: all three surfaces name the committed outcome
    /// (pre-commit stall; close by decomposition + mechanism
    /// pins) and the test count is corrected.
    #[test]
    fn defect_m_w23pu_rev1_rerun_outcome_claims() {
        let tr = read_anchor(TRACKER);
        let row = tr
            .lines()
            .find(|l| l.starts_with("| w23-post-userspace |"))
            .unwrap_or("");
        assert!(
            !row.contains("the re-run shows boot-2's own")
                && !row.contains("cap-honest terminal bound"),
            "TRACK-U row still claims a live boot-2 crossing the \
             committed log contradicts (resets=0, gen=0, zero \
             bound prints, poweroff at exits=17250)"
        );
        assert!(
            !row.contains("4 tests"),
            "TRACK-U row still miscounts the pin file's tests (5)"
        );
        let lib = read_anchor(LIB_RS);
        let decl_at = lib
            .find("pub mod r_w23_post_userspace;")
            .expect("impl END decl");
        let tail = window_before(&lib, decl_at, 2200);
        assert!(
            !tail.contains("reaches its own userspace crossing")
                && !tail.contains("w17r cap's honest shutdown"),
            "lib.rs END-decl comment still claims the re-run \
             reached a boot-2 crossing + cap shutdown the \
             committed log contradicts"
        );
        let gi = read_anchor(GITIGNORE);
        assert!(
            !gi.contains("boot-2's own userspace crossing")
                && !gi.contains("gen=2 commit")
                && !gi.contains("shutdown-at-cap terminal census"),
            ".gitignore comment still claims the committed log \
             records a crossing/gen=2/cap-shutdown it does not"
        );
        // FIXED also requires each surface to name the actual
        // committed outcome (any of the honest phrases).
        let honest = |s: &str| {
            [
                "pre-commit",
                "stall",
                "decomposition",
                "resets=0",
                "never reaches",
                "17250",
            ]
            .iter()
            .any(|h| s.contains(h))
        };
        assert!(
            honest(row),
            "TRACK-U row does not name the committed outcome \
             (pre-commit stall / close-by-decomposition)"
        );
        assert!(
            honest(tail),
            "lib.rs END-decl comment does not name the committed \
             outcome"
        );
        let gi_neg = gi.find("!kernel/logs/w23-post-userspace").unwrap_or(0);
        let gi_window = window_before(&gi, gi_neg, 1500);
        assert!(
            honest(gi_window),
            ".gitignore comment does not name the committed \
             outcome"
        );
    }

    /// F-W23PU-REV-2 (m): the "945" tail anchor is mislabeled
    /// (the doc's stated window `reboot: Restarting system`
    /// :121062 -> banner :125376 measures 846 exits; the real
    /// 945 spans [last CPL3 exit :120560, banner] and includes
    /// 19 exits the streak's kernel-rip-only currency cannot
    /// count) and the sidecar's "the bound fired at
    /// 945+7266=8211 >= 8192" is mechanically impossible (the
    /// counter prints exactly 8192 at the trip). The true
    /// streak split is 926 kernel-rip + 7266 boot-2 = 8192.
    /// FIXED: the surfaces name the kernel-rip currency, the
    /// 945 figure is re-anchored or dropped, and the 8211 sum
    /// is gone.
    #[test]
    fn defect_m_w23pu_rev2_streak_arithmetic() {
        let doc = read_anchor(LANE_DOC);
        let sc = read_anchor(LANE_SIDECAR);
        assert!(
            !doc.contains(
                "the log lines between the `reboot: Restarting system` flush and the second banner"
            ),
            "the 945 figure's stated anchor still mismatches the \
             measured window (846 exits :121062..125376; 945 spans \
             the last-CPL3-exit window incl. 19 unstreakable exits)"
        );
        assert!(
            !doc.contains("= 945 boot-1 restart tail + 7266 boot-2 bring-up")
                && !doc.contains("boundary rounding"),
            "the doc still papers the 19-exit mismatch as rounding"
        );
        assert!(
            !sc.contains("945+7266=8211") && !sc.contains("fired at 945"),
            "sidecar still claims the impossible 8211 >= 8192 sum \
             (the bound prints the counter verbatim: exactly 8192)"
        );
        let honest = doc.contains("926") || doc.contains("kernel-rip");
        assert!(
            honest,
            "the doc never names the streak's kernel-rip-only \
             currency (926 tail + 7266 boot-2 = 8192)"
        );
    }

    /// F-W23PU-REV-3 (m): the falsified "real userspace" claim
    /// stands uncorrected in the ledger -- W23_SECOND_PASS.md
    /// :115-125 still asserts boot-2 "reached real userspace
    /// and re-executed `reboot -f` (a live task sits parked at
    /// sys_reboot(169)...)". The committed carrier falsifies
    /// it (all C-3 evidence: the nr=169 frame is boot-1's
    /// in-flight syscall printed off a stale slot table;
    /// boot-2 produced zero CPL3 exits), and the second-pass
    /// review's C-3 even ordered the nr=169 print (:120567)
    /// after the commit (:122529) it predates. FIXED: the doc
    /// names the nr=169 frame boot-1 in-flight residue and
    /// withdraws the real-userspace reading.
    #[test]
    fn defect_m_w23pu_rev3_second_pass_ledger() {
        let spdoc = read_anchor(SP_DOC);
        assert!(
            !spdoc.contains("reached real userspace")
                && !spdoc.contains("device drains -> real userspace")
                && !spdoc.contains("re-executed `reboot -f`"),
            "W23_SECOND_PASS.md still asserts boot-2 reached \
             real userspace -- falsified by its own committed \
             carrier (zero post-commit CPL3 exits; the nr=169 \
             frame is boot-1's in-flight syscall residue)"
        );
        let honest = ["in-flight", "residue", "never reached", "never crossed"]
            .iter()
            .any(|h| spdoc.contains(h));
        assert!(
            honest,
            "W23_SECOND_PASS.md does not name the nr=169 frame \
             as boot-1's in-flight/residue frame"
        );
    }

    /// F-W23PU-REV-4 (n): "two runs ... exits=17252 / 17250" --
    /// only the 17250 run is committed (sha256 matches the
    /// .cmd.txt iteration record); no artifact exists for a
    /// second run. FIXED: the surfaces name the committed run
    /// alone (or the second run's artifact is committed).
    #[test]
    fn defect_n_w23pu_rev4_second_run_uncommitted() {
        let doc = read_anchor(LANE_DOC);
        let sc = read_anchor(LANE_SIDECAR);
        assert!(
            !doc.contains("two runs") && !doc.contains("17252"),
            "lane doc still claims a second uncommitted run"
        );
        assert!(
            !sc.contains("two runs") && !sc.contains("17252"),
            "sidecar still claims a second uncommitted run"
        );
    }

    /// F-W23PU-REV-5 (n): "running task comm=swapper at the
    /// bound" overstates the census -- the committed dump has
    /// no running-task marker: it prints the task-list head
    /// `w16 task pid=1 comm=swapper/0 st=0x102 oncpu=0`, a
    /// kernel-thread-only table, `w15 pid1: not found`, and
    /// dead pid1 ptregs (cs=0x1f0f ip=0x0 usp=0x0); every task
    /// reads oncpu=0. FIXED: the doc names the printed fields
    /// (task-list head comm=swapper/0, all oncpu=0) rather
    /// than asserting a running task.
    #[test]
    fn defect_n_w23pu_rev5_running_task_label() {
        let doc = read_anchor(LANE_DOC);
        assert!(
            !doc.contains("running task `comm=swapper`")
                && !doc.contains("running task comm=swapper"),
            "lane doc still labels an oncpu=0 census row as the \
             running task"
        );
        let honest = doc.contains("oncpu=0")
            || doc.contains("task-list head")
            || doc.contains("task list head");
        assert!(
            honest,
            "lane doc does not name the printed census fields \
             (task-list head comm=swapper/0, all oncpu=0)"
        );
    }

    /// F-W23PU-REV-6 (n): "each HLT exit = one park delivery
    /// cycle (1266 deliveries, mostly lapic due)" mismatches
    /// the census -- `w15 done: ... wake_deliveries=4` for the
    /// whole run; the 1266 are boot-2 HLT exits / park-poll
    /// cycles, not deliveries. FIXED: the doc names park-poll
    /// cycles (and/or cites wake_deliveries=4).
    #[test]
    fn defect_n_w23pu_rev6_delivery_count() {
        let doc = read_anchor(LANE_DOC);
        assert!(
            !doc.contains("1266 deliveries"),
            "lane doc still calls the 1266 HLT exits 'deliveries' \
             (census: wake_deliveries=4)"
        );
        let honest = doc.contains("wake_deliveries")
            || doc.contains("park-poll")
            || doc.contains("park poll");
        assert!(
            honest,
            "lane doc does not name the park-poll cycle count \
             (wake_deliveries=4 in the committed census)"
        );
    }
}
