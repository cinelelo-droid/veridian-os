//! Pins for lane `w23-post-userspace` -- the e2e root-cause + close
//! of the `w15 post-userspace bound: 8192 kernel exits` named by the
//! w23-second-pass lane: after the w17r reset door commits (gen=1),
//! boot-2 runs decompressor -> banner -> earlycon -> PCI enum ->
//! idle churn, then trips the post-userspace bound at stage=console.
//!
//! ROOT CAUSE (zero kernel/src bytes): the 8192 exits decompose as
//! ~945 boot-1 restart-tail + 7266 boot-2 bring-up (I/O 4242 = 58%:
//! earlycon flush 2353 + PCI-cfg 1670 + RTC 72 + virtio 37;
//! WRMSR-0x6e0 1393 + HLT 1266 TSC-deadline idle; EPT 236; CPUID
//! 103). No wedge class -- every exit is faithfully served work and
//! boot-2 was mid-boot at guest-t 7.197 s. The bound misfires
//! because `w15_first_user_rip` (and its census cousins) survive
//! the w17r commit re-arm: boot-1's ring-3 crossing kept arming
//! "post-userspace" accounting, so boot-2's normal bring-up churn
//! counted against it. Same-class residue: the w18 frame-census
//! slots keyed off boot-1 stack tops printed boot-1's parked
//! nr=169 sys_reboot frame as "live" at the bound -- the residue
//! that read as "boot-2 userspace" to the previous lane.
//!
//! FIX (vmm_smoke only): the commit-reset block now re-arms the
//! frontier census (`w15_first_user_rip = u64::MAX`,
//! `w15_first_user_exit`, `w15_last_user_rip`, `w15_post_streak`,
//! `w15_exc_dumped`, `w15_exc_lines`) and the W18 table
//! (`samples/slot_n/slot_ovf/nr_seen/nr_done/nr_err/first_ret`) --
//! each boot's bound measures its own post-userspace churn and the
//! `w15 userspace` crossing print fires per boot.
//!
//! SECONDARY: the committed second-pass log predates the
//! w23-irq-storm merge (zero `w23` census lines, `vec30=43`); the
//! boot-2 `No irq handler for 0.48` x10 at guest-t 7.197 is the
//! same vec30 fabrication that lane killed -- dead at tip.

#[cfg(test)]
mod tests {
    use crate::source_pins::read_anchor;
    use crate::successor_admits;

    const LEG: &str = "vmm_smoke/src/linux_leg.rs";
    const LANE_DOC: &str = "docs/tracku/W23_POST_USERSPACE.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/w23-post-userspace.cmd.txt";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB: &str = "kernel/tests/r01a-host/src/lib.rs";
    const GITIGNORE: &str = ".gitignore";
    const LOG_BEFORE: &str = "kernel/logs/w23-second-pass/carrier-release.host-smp1-m768.log";
    const LOG_AFTER: &str = "kernel/logs/w23-post-userspace/carrier-release.host-smp1-m768.log";

    /// The fix shape: the w17r commit block re-arms the w15 frontier
    /// census and the w18 frame table beside the sibling latches it
    /// already reset -- and the resets sit INSIDE the commit arm
    /// (between the `w17r_starve_n = 0;` sibling reset and the
    /// `w17r_script_off` script re-feed).
    #[test]
    fn mechanism_frontier_census_rearm() {
        let leg = read_anchor(LEG);
        let starve = leg
            .find("w17r_starve_n = 0;")
            .expect("commit block sibling reset");
        let script = leg.find("w17r_script_off = 0;").expect("script re-feed");
        assert!(starve < script, "commit block order drifted");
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
        // The bound itself is unchanged -- same streak arm, same
        // 8192 figure, same census dump on trip.
        for needle in [
            "w15_post_streak += 1;",
            "w15_post_streak >= 8192",
            "[vmm_smoke] w15 post-userspace bound: ",
            "w15_last_user_rip",
        ] {
            assert!(leg.contains(needle), "bound armature lost {needle}");
        }
        // The crossing print still fires only on a fresh latch.
        assert!(
            leg.contains("if w15_first_user_rip == u64::MAX {"),
            "crossing gate lost"
        );
        assert!(
            leg.contains("[vmm_smoke] w15 userspace: rip="),
            "crossing print lost"
        );
    }

    /// The committed BEFORE log (w23-second-pass) carries the
    /// stale-latch signature verbatim: one crossing print only, the
    /// bound's own line, stage=console, the boot-1-residue nr=169
    /// live frame, and zero post-commit user frames.
    #[test]
    fn carrier_log_before_stale_latch() {
        let log = read_anchor(LOG_BEFORE);
        let find = |n: &str| log.matches(n).count();
        // One crossing print for the whole run (boot-1's).
        assert_eq!(
            find("[vmm_smoke] w15 userspace: rip="),
            1,
            "boot-2 crossing phantom"
        );
        assert!(
            find("w15 userspace: rip=0x40216f @exit=6073") >= 1,
            "boot-1 crossing line lost"
        );
        // The bound, verbatim.
        assert!(
            find(
                "w15 post-userspace bound: 8192 kernel exits, last \
                 user rip=0x49d890"
            ) >= 1,
            "bound line lost"
        );
        // Boot-2 never reached CPL3: stage=console.
        assert!(
            find("w19sb done: resets=1 stage=console exits=28431") >= 1,
            "stage census lost"
        );
        // The nr=169 residue frame: boot-1's init in-flight inside
        // sys_reboot (fee1dead/28121969/0x1234567), ax the
        // -ENOSYS in-flight stamp -- printed as "live" from boot-1's
        // stale slot table.
        assert!(
            find(
                "w18 live nr=169 ip=0x4837a0 \
                 di=0xfffffffffee1dead si=0x28121969 \
                 dx=0x1234567 ax=0xffffffffffffffda hits=384"
            ) >= 1,
            "residue frame lost"
        );
        assert!(
            find(
                "w18 new nr=169 ip=0x4837a0 di=0xfffffffffee1dead \
                 si=0x28121969 dx=0x1234567 r10=0x0 @exit=20222"
            ) >= 1,
            "nr=169 first sighting lost"
        );
        // The log predates the w23-irq-storm merge: zero w23 census
        // lines, vec30 fabrications live.
        assert_eq!(find("w23 done:"), 0, "w23 census in a pre-merge log");
        assert!(find("vec30=43") >= 1, "vec30 census lost");
        assert_eq!(
            find("No irq handler for 0.48") >= 10,
            true,
            "0.48 storm lines lost"
        );
        // The commit door chain, verbatim.
        assert!(find("w17r reset commit n=1 @exits=20611 gen=1") >= 1);
        assert!(find("w19sb member restored=3540p") >= 1);
    }

    /// The AFTER log (this lane's carrier at tip): boot-1 runs
    /// cleanly with the re-arm in tree (one crossing print, vec30=0,
    /// the same uptime shape) and the run ends on the pre-existing
    /// serial-feed / blk-pacing stall -- the w20 script freezes at
    /// 28/52, the w17 reboot driver never queues, init powers off.
    /// The bound itself never fires. The stall is the lane's named
    /// residual, pinned verbatim here so a future fix flips these
    /// to a commit-reaching signature.
    #[test]
    fn carrier_log_after_close_signature() {
        let log = read_anchor(LOG_AFTER);
        let find = |n: &str| log.matches(n).count();
        // Boot-1 healthy: one crossing print, script armed.
        assert_eq!(
            find("[vmm_smoke] w15 userspace: rip="),
            1,
            "boot-1 crossing count drifted"
        );
        assert!(
            find("[vmm_smoke] w13 script armed n=1") >= 1,
            "script arm lost"
        );
        // Tip carries the irq-storm fix: zero vec30 fabrications.
        assert!(find("w23 done: vec30=0") >= 1, "vec30 census lost");
        // The residual stall, verbatim: the w20 feed froze mid
        // `cat /proc/version`, the reboot driver never queued, and
        // the run ended on the guest's own poweroff.
        assert!(
            find("w20 done: scq=28 script=28/52") >= 1,
            "w20 stall point drifted"
        );
        assert!(
            find(
                "w17r done: reqs=0 kbd=0 cf9=0 triple=0 commit=0 \
                 defer=0 refused=0 gen=0 pending=0 script=0/90"
            ) >= 1,
            "w17r census lost"
        );
        assert!(
            find("w19sb done: resets=0 stage=none") >= 1,
            "stage census lost"
        );
        // The blk-pacing evidence: only two svc'd reads (the kernel
        // probe + one late read), the dd pipeline parked in
        // io_schedule, and the MSI raises for the blk door.
        assert!(
            find(
                "w11 svc type=0 sector=0x0 bytes=4096 status=0 \
                 descs=4"
            ) >= 1,
            "kernel probe svc lost"
        );
        assert!(
            find(
                "w11 svc type=0 sector=0x0 bytes=16384 status=0 \
                 descs=4"
            ) >= 1,
            "late blk svc lost"
        );
        assert!(find("w14 irq inject addr=0xfee00000 data=0x21") >= 2);
        assert!(find("chains=2") >= 1, "chain census lost");
        assert!(find("comm=0x6464") >= 1, "dd task lost");
        assert!(find("st=0x102") >= 1, "io-sleep state lost");
        // The named bound never fired -- the stale-latch window is
        // gone even without a commit (no boot-2 churn to miscount).
        assert_eq!(
            find("w15 post-userspace bound"),
            0,
            "bound fired pre-commit"
        );
    }

    /// The lane doc carries the decomposition, the stale-latch root
    /// cause, the close shape, and the honest residuals.
    #[test]
    fn docs_hold_root_cause() {
        let doc = read_anchor(LANE_DOC);
        for needle in [
            "w23-post-userspace",
            "8192",
            "w15_first_user_rip",
            "7266",
            "4242",
            "2353",
            "1670",
            "0x3f8",
            "0xcf8",
            "0x6e0",
            "822b56ce",
            "pv_native_safe_halt",
            "nr=169",
            "stage=console",
            "vec30",
            "w18",
            "swapper",
        ] {
            assert!(doc.contains(needle), "lane doc missing {needle}");
        }
    }

    /// Lane bookkeeping: END-row, sorted MODS/ROWS admits, END decl,
    /// sidecar, gitignore negation, US-ASCII.
    #[test]
    fn lane_bookkeeping() {
        let tracker = read_anchor(TRACKER);
        assert!(
            tracker.contains("| w23-post-userspace |"),
            "TRACK-U row missing"
        );
        let lib = read_anchor(LIB);
        for needle in [
            "\"r_w23_post_userspace\"",
            "\"| w23-post-userspace |\"",
            "pub mod r_w23_post_userspace;",
        ] {
            assert!(lib.contains(needle), "lib.rs missing {needle}");
        }
        let sidecar = read_anchor(SIDECAR);
        for needle in ["w23-post-userspace", "RUNNER", "VERDICT"] {
            assert!(sidecar.contains(needle), "sidecar missing {needle}");
        }
        let gitignore = read_anchor(GITIGNORE);
        assert!(
            gitignore.contains("!kernel/logs/w23-post-userspace/**/*.log"),
            "gitignore negation missing"
        );
        for path in [
            LANE_DOC,
            SIDECAR,
            "kernel/tests/r01a-host/src/r_w23_post_userspace.rs",
        ] {
            assert!(read_anchor(path).is_ascii(), "non-ASCII: {path}");
        }
        assert!(successor_admits("pub mod r_w23_post_userspace;"));
        assert!(successor_admits("| w23-post-userspace |"));
    }
}
