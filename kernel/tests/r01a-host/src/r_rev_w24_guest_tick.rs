//! Lane `rev-w24-guest-tick`: the hostile independent review of
//! `w24-guest-tick` (impl `b65d2b2fa`, merged into
//! `wave1/integration` at `f0dd1563e`). Verdict: **REVISE** --
//! 0 critical / 0 major / 1 minor / 3 notes. Review doc
//! `docs/reviews/REVIEW-W24-GUEST-TICK.md`; evidence
//! `kernel/logs/rev-w24-guest-tick/`.
//!
//! Green re-derivation pins cover the claims that held up: the
//! guest's LAPIC TSC-deadline binding (`lvtt=0x400ec svr=0x1ff`,
//! `io_dlv=0 pit_edges=0 rtc_fires=0` here and on every spot-
//! checked prior committed carrier), the removed anchor
//! (`tsc_accum` / `TSC_TICKS_PER_EXIT` / the `max(accum,
//! deadline)` arm-time seed all present verbatim at merge first
//! parent `b738f8dc5`, all absent at HEAD), the faithful
//! replacement (verbatim store, one-shot comparator on
//! `guest_tsc() == _rdtsc()` with no RDTSC exiting armed and
//! CPUID 0x15 advertising the host's real 2.4 GHz), the live
//! semantics (a far-future arm fires zero times in 16 ticks; a
//! past arm fires once, `take_due` yields 0xec, the latch
//! consumes), the committed censuses (`fires=25315` ==
//! `due=25315` == 25,315 arms; `vec30=0 io=0 pic=0 pend=0`), the
//! tickprobe COM1 needles decoded off the interleaved stream
//! (j0, mono, `nsleep rc=0 dt_ms=38x dj=9`, `poll rc=0
//! dt_ms=395 dj=12`, `sysinfo uptime=61s`, the
//! `jiffies=advancing sleeps=waking` verdict, `done`), the
//! unchanged disarmed `w15 park bound: 2048 polls` teardown
//! escape plus the wired ~1 s / ~10 s armed-park bounds, the
//! downstream probes (`w19 rngprobe end`, `tx_echo=12052`, `w21
//! conprobe done`), the impl production scope, and clean
//! teardown.
//!
//! Four `defect_*` pins assert the corrected states and stay
//! expected-red until a corr lane heals them:
//!
//! - `defect_m_w24gt_rev1_delivery_distance_mischaracterized`
//!   -- the doc claims deliveries land "6-to-7000+ log lines
//!   (hundreds-to-thousands of VM exits) after their arm,
//!   versus ~1 exit under the removed anchor". Re-derived on
//!   BOTH committed carriers: the printed set is the
//!   `w23_inj_trace` shared 64-line budget spent on the first
//!   59 due commits; the arm-to-printed-inj distance is
//!   min=6/median=6/p90=184/max=7398 log lines -- identical on
//!   the PRE-FIX w24-virtio-rng carrier -- and ~1-2 exits in
//!   exit space on both models. The cited metric shows zero
//!   contrast with the anchor; the real discriminator is
//!   real-time ordering (tickprobe) plus the semantic pin.
//!   FIXED: the doc names the measured shape and drops the
//!   exit-distance framing.
//! - `defect_n_w24gt_rev2_single_rip_overstatement` -- "all at
//!   the same rip=0xffffffff813d17a0 arm site" is falsified:
//!   25310/25315 arms commit at that rip; the run's first five
//!   arms come through a second WRMSR door at
//!   `rip=0xffffffff812d391d`. FIXED: the doc names the second
//!   door (or drops "all").
//! - `defect_n_w24gt_rev3_apolls_overread` -- `apolls=0` with
//!   `wake=0`/`wake_deliveries=0` means the park loop never
//!   observed an armed deadline at all; the doc's gloss
//!   "deadlines delivered before their ~1 s grace" attributes
//!   a delivery-lateness property the counter does not
//!   measure. FIXED: the doc names the unexercised armed-park
//!   path (deliveries came through the serviced-exit `due`
//!   door).
//! - `defect_n_w24gt_rev4_authored_emdash` -- the impl delta
//!   adds a fresh em-dash in `r_w10_guest_tick.rs`
//!   ("root-cause <em-dash> see") and re-wraps one into `consumer.rs`
//!   ("<em-dash> one-shot comparator on the") against the US-ASCII
//!   authored-bytes discipline. FIXED: `--` in both spans.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor, repo_root};
    use crate::successor_admits;
    use std::process::Command;

    const SELF_RS: &str = "kernel/tests/r01a-host/src/r_rev_w24_guest_tick.rs";
    const CONSUMER_RS: &str = "vmm_smoke/src/boot/consumer.rs";
    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const VMX_RS: &str = "kernel/src/arch/x86_64/vmx.rs";
    const TICKPROBE_C: &str = "tools/linux-guest/src/tick-probe.c";
    const GUEST_INIT: &str = "tools/linux-guest/rootfs-overlay/init";
    const POST_BUILD: &str = "tools/linux-guest/post-build.sh";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const LANE_DOC: &str = "docs/tracku/W24_GUEST_TICK.md";
    const LANE_SIDECAR: &str = "kernel/logs/solo-integration/w24-guest-tick.cmd.txt";
    const IMPL_PIN: &str = "kernel/tests/r01a-host/src/r_w24_guest_tick.rs";
    const W10_PIN: &str = "kernel/tests/r01a-host/src/r_w10_guest_tick.rs";
    const REVIEW_DOC: &str = "docs/reviews/REVIEW-W24-GUEST-TICK.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/rev-w24-guest-tick.cmd.txt";
    const GITIGNORE: &str = ".gitignore";
    const CARRIER_LOG: &str = "kernel/logs/w24-guest-tick/carrier-release.host-smp1-m768.log";
    const CARRIER_CMD: &str = "kernel/logs/w24-guest-tick/carrier-release.host-smp1-m768.cmd.txt";
    const CONTROL_LOG: &str = "kernel/logs/w24-virtio-rng/carrier-release.host-smp1-m768.log";

    /// The committed log's lines that contain `prefix`.
    fn log_lines<'a>(log: &'a str, prefix: &str) -> Vec<&'a str> {
        log.lines().filter(|l| l.contains(prefix)).collect()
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

    /// Byte-offset of a needle's first hit (ordered asserts).
    fn at(src: &str, needle: &str) -> usize {
        src.find(needle)
            .unwrap_or_else(|| panic!("missing needle {needle}"))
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

    /// True when `needle` is a subsequence of `hay`.
    fn subseq_of(hay: &str, needle: &str) -> bool {
        subseq_end(hay, needle).is_some()
    }

    /// Byte offset of `needle`'s final character as a
    /// subsequence of `hay` (None when not a subsequence) --
    /// feeds ordered-needle assertions.
    fn subseq_end(hay: &str, needle: &str) -> Option<usize> {
        let mut pos = 0usize;
        let b = hay.as_bytes();
        let mut last = 0usize;
        for &c in needle.as_bytes() {
            match b[pos..].iter().position(|&x| x == c) {
                Some(f) => {
                    last = pos + f;
                    pos += f + 1;
                }
                None => return None,
            }
        }
        Some(last)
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

    /// Line-numbered matches of `needle` in `src` (census aid).
    fn line_hits(src: &str, needle: &str) -> Vec<usize> {
        src.lines()
            .enumerate()
            .filter(|(_, l)| l.contains(needle))
            .map(|(i, _)| i)
            .collect()
    }

    // --- A. green re-derivation pins -----------------------

    /// Carrier identity: sha256 + line count both against the
    /// committed `.cmd.txt`; the guest's own cmdline echo
    /// carries `tickprobe` re-armed at the tail.
    #[test]
    fn carrier_identity_and_cmdline_tail() {
        assert!(anchor_path(CARRIER_LOG).exists(), "carrier log missing");
        let log = read_anchor(CARRIER_LOG);
        assert_eq!(log.lines().count(), 339_670, "carrier line count drifted");
        let cmd = read_anchor(CARRIER_CMD);
        for needle in [
            "iter1_log_sha256=6d67982a641877c632d59da2b0308601753b839540d133d5bb0daf2f83b4ee7a",
            "iter1_terminal_marker=observed",
            "exit_status=0",
            "backend=nested-VMX-KVM-Intel",
        ] {
            assert!(cmd.contains(needle), "carrier cmd.txt missing {needle}");
        }
        let leg = read_anchor(LEG_RS);
        assert!(
            leg.contains("reboot=t rngprobe tickprobe\\0"),
            "CMDLINE tail missing the tickprobe re-arm"
        );
        let com1 = com1_stream(&log);
        assert!(
            subseq_of(
                &com1,
                "Command line: console=ttyS0,115200 earlycon=uart,io,0x3f8,115200 nokaslr rdinit=/init rodata=off pfprobe conprobe loglevel=3 nohz=off reboot=t rngprobe tickprobe"
            ),
            "guest cmdline echo lost the tickprobe tail"
        );
    }

    /// ROOT CAUSE re-derived: the anchored accumulator is
    /// present verbatim at the merge's first parent and fully
    /// absent at HEAD; the control carrier's 1:1 arm->fire loop
    /// (`due=24688` == 24,688 arms) is the committed symptom.
    #[test]
    fn root_cause_anchor_present_at_parent_absent_at_head() {
        let parent = git_show("b738f8dc5", CONSUMER_RS);
        for needle in [
            "pub const TSC_TICKS_PER_EXIT: u64 = 30_000_000;",
            "tsc_accum: u64",
            "if value > self.tsc_accum",
            "self.tsc_accum = value;",
            "self.tsc_accum += TSC_TICKS_PER_EXIT;",
            "self.tsc_accum >= self.tsc_deadline",
        ] {
            assert!(
                parent.contains(needle),
                "first-parent consumer.rs missing anchor needle {needle}"
            );
        }
        let head = read_anchor(CONSUMER_RS);
        for needle in ["tsc_accum", "TSC_TICKS_PER_EXIT"] {
            assert!(!head.contains(needle), "anchor residue at HEAD: {needle}");
        }
        let control = read_anchor(CONTROL_LOG);
        let arms = line_hits(&control, "w8 msr w0x6e0").len();
        let done = last_census(&control, "w23 done:");
        assert_eq!(arms, 24_688, "control arm count drifted");
        assert_eq!(
            census_field_u64(done, "due"),
            Some(arms as u64),
            "control due != arms -- the early-fire loop"
        );
    }

    /// THE FIX re-derived in source: verbatim TSCD store, the
    /// one-shot comparator on the guest's real TSC,
    /// consume-on-fire, and the new census/accessor surface.
    #[test]
    fn faithful_comparator_source() {
        let c = read_anchor(CONSUMER_RS);
        for needle in [
            "LAPIC_TSCD_MSR => {",
            "self.tsc_deadline = value;",
            "self.tsc_deadline != 0 && now >= self.tsc_deadline {\n                    self.tsc_deadline = 0;\n                    if can_fire && !self.pending {", /* heal (integrator, ext-timer union): comparator restructured -- can_fire hoisted, guest_tsc() arrives as tick_at(now); same one-shot semantics */
            "self.tsc_deadline = 0;",
            "self.tsc_fires += 1;",
            "pub fn deadline_armed(&self) -> bool {\n        self.tsc_deadline != 0",
            "pub fn guest_tsc() -> u64 {",
            "_rdtsc()",
            "(1, 96, 25_000_000, 0)",
        ] {
            assert!(c.contains(needle), "consumer.rs missing {needle}");
        }
        // No RDTSC exiting in the VMCS proc controls; no
        // enable-RDTSCP in secondary controls.
        let vmx = read_anchor(VMX_RS);
        assert!(
            !vmx.contains("CPU_BASED_RDTSC_EXITING"),
            "RDTSC exiting armed -- guest TSC would not be host TSC"
        );
        assert!(
            !vmx.contains("ENABLE_RDTSCP"),
            "RDTSCP enabled but CPUID hides it"
        );
    }

    /// The fix's semantics, driven live on the merged model: a
    /// far-future arm fires zero times across 16 ticks; a
    /// past-due arm fires exactly once and yields vec 0xec; a
    /// zero arm is disarmed state, never a fire.
    #[test]
    fn lapic_tsc_deadline_semantics_live() {
        use crate::vmm_boot::consumer::{guest_tsc, Lapic, LAPIC_LVTT, LAPIC_SVR, LAPIC_TSCD_MSR};
        let mut apic = Lapic::new();
        apic.write(LAPIC_SVR, (1 << 8) | 0xff);
        apic.write(LAPIC_LVTT, (0b10 << 17) | 0xec);
        assert!(!apic.deadline_armed(), "fresh lapic armed");
        apic.write(LAPIC_TSCD_MSR, guest_tsc() + 1_000_000_000_000);
        for _ in 0..16 {
            apic.tick();
        }
        assert!(!apic.due(), "far-future arm fired early");
        assert_eq!(apic.tsc_fires(), 0, "far-future arm counted a fire");
        assert!(apic.deadline_armed(), "far-future arm was consumed");
        apic.write(LAPIC_TSCD_MSR, guest_tsc() - 1);
        apic.tick();
        assert!(apic.due(), "past deadline did not fire");
        assert_eq!(apic.take_due(), Some(0xec), "due vector not 0xec");
        assert_eq!(apic.tsc_fires(), 1, "fire census drifted");
        assert!(!apic.due(), "fire latched more than once");
        assert!(!apic.deadline_armed(), "fire did not consume the arm");
        // Zero disarms: an arm of 0 is the disarmed state.
        apic.write(LAPIC_TSCD_MSR, 0);
        for _ in 0..16 {
            apic.tick();
        }
        assert!(!apic.due(), "disarm fired");
        assert_eq!(apic.tsc_fires(), 1, "disarm counted a fire");
    }

    /// The guest binds LAPIC TSC-deadline and nothing else:
    /// LVTT mode 0b10 + SVR bit8 on the committed dump; PIT,
    /// RTC, and ioapic deliveries all zero on this run and on
    /// the spot-checked prior committed carriers.
    #[test]
    fn lapic_bind_and_zero_alternates() {
        let log = read_anchor(CARRIER_LOG);
        assert!(
            log.contains(
                "w10 lapic lvtt=0x400ec svr=0x1ff tmict=0 tmcct=0 pending=0 dl=0x0 fires="
            ),
            "lapic dump missing lvtt=0x400ec svr=0x1ff"
        );
        let w12 = last_census(&log, "w12 done:");
        assert_eq!(census_field_u64(w12, "pit_edges"), Some(0));
        assert_eq!(census_field_u64(w12, "rtc_fires"), Some(0));
        let w16 = last_census(&log, "w16intx done:");
        assert_eq!(census_field_u64(w16, "io_dlv"), Some(0));
        assert_eq!(census_field_u64(w16, "pic_dlv"), Some(0));
        assert_eq!(census_field_u64(w16, "inj"), Some(0));
        assert_eq!(census_field_u64(w16, "vec30"), Some(0));
        for other in [
            "kernel/logs/w24-virtio-rng/carrier-release.host-smp1-m768.log",
            "kernel/logs/w23-tcp-handshake/carrier-release.host-smp1-m768.log",
            "kernel/logs/w24-http-fetch/carrier-release.host-smp1-m768.log",
            "kernel/logs/w23-post-userspace/carrier-release.host-smp1-m768.log",
        ] {
            let l = read_anchor(other);
            assert_eq!(
                census_field_u64(last_census(&l, "w16intx done:"), "io_dlv"),
                Some(0),
                "{other} io_dlv nonzero"
            );
            assert_eq!(
                census_field_u64(last_census(&l, "w12 done:"), "pit_edges"),
                Some(0),
                "{other} pit_edges nonzero"
            );
            assert_eq!(
                census_field_u64(last_census(&l, "w12 done:"), "rtc_fires"),
                Some(0),
                "{other} rtc_fires nonzero"
            );
        }
    }

    /// No-fabrication census: every fire committed its due
    /// vector, the fire count equals the arm count, spurious
    /// classes are all zero, and nothing is left pending.
    #[test]
    fn fires_equal_arms_equal_due_census() {
        let log = read_anchor(CARRIER_LOG);
        let arms = line_hits(&log, "w8 msr w0x6e0").len() as u64;
        assert_eq!(arms, 25_315, "arm census drifted");
        let done = last_census(&log, "w23 done:");
        assert_eq!(census_field_u64(done, "fires"), Some(arms));
        assert_eq!(census_field_u64(done, "due"), Some(arms));
        assert_eq!(census_field_u64(done, "vec30"), Some(0));
        assert_eq!(census_field_u64(done, "io"), Some(0));
        assert_eq!(census_field_u64(done, "pic"), Some(0));
        assert_eq!(census_field_u64(done, "pend"), Some(0));
        assert_eq!(census_field_u64(done, "apolls"), Some(0));
        assert_eq!(census_field_u64(done, "wake"), Some(0));
        assert!(
            !log.contains("Spurious"),
            "guest logged a spurious LAPIC timer interrupt"
        );
    }

    /// GUEST-SIDE PROOF: the tickprobe needles decoded off the
    /// UART-interleaved COM1 stream -- every masked needle the
    /// doc prints is a real subsequence of the committed bytes.
    #[test]
    fn guest_tickprobe_needles_subsequence_verified() {
        let log = read_anchor(CARRIER_LOG);
        let com1 = com1_stream(&log);
        for needle in [
            "[tickprobe] begin",
            "j0=429466787",
            "mono=46",
            "449",
            "nsleep rc=0 dt_ms=38",
            "j=429466796 dj=9",
            "poll rc=0 dt_ms=395",
            "j=429466808 dj=12",
            "sysinfo uptime=61s",
            "verdict jiffies=advancing sleeps=waking",
            "[tickprobe] done",
        ] {
            assert!(subseq_of(&com1, needle), "COM1 missing {needle}");
        }
        // Ordering: begin < j0 < nsleep < poll < sysinfo <
        // verdict < done, each a subsequence of the stream
        // strictly after the previous needle's end.
        let mut pos = 0usize;
        for needle in [
            "[tickprobe] begin",
            "j0=42946678",
            "nsleep rc=0",
            "poll rc=0",
            "sysinfo uptime=61s",
            "verdict jiffies=advancing sleeps=waking",
            "[tickprobe] done",
        ] {
            let end = subseq_end(&com1[pos..], needle)
                .unwrap_or_else(|| panic!("{needle} not after previous"));
            pos += end + 1;
        }
    }

    /// The armed-park bounds are wired in source; the unchanged
    /// disarmed 2048-poll bound is the teardown-era escape that
    /// actually printed; the armed path counters stayed zero.
    #[test]
    fn bounds_wired_and_disarmed_escape_verbatim() {
        let leg = read_anchor(LEG_RS);
        for needle in [
            "W15_PARK_POLL_BOUND: u64 = 2048",
            "W24_DUE_GRACE_TSC",
            "W24_ARMED_PARK_TSC",
            "w24_apolls += 1",
            "deadline_armed()",
        ] {
            assert!(leg.contains(needle), "linux_leg missing {needle}");
        }
        let log = read_anchor(CARRIER_LOG);
        assert!(
            log.contains("w15 park bound: 2048 polls without a deliverable vector if=1"),
            "disarmed bound line drifted"
        );
        let w15 = last_census(&log, "w15 done: halt_entries");
        assert_eq!(census_field_u64(w15, "wake_deliveries"), Some(0));
        assert!(w15.contains("park_polls=2313"), "park census drifted");
    }

    /// The tickprobe persona is wired: the probe source carries
    /// the times/nanosleep/poll/sysinfo calls, the /init gate
    /// orders it FIRST among the probe blocks, and the
    /// Buildroot post-build compiles it into the rootfs.
    #[test]
    fn tickprobe_persona_wired() {
        let probe = read_anchor(TICKPROBE_C);
        for needle in [
            "times(",
            "nanosleep",
            "poll(",
            "sysinfo",
            "ioperm",
            "jiffies=%s sleeps=%s",
        ] {
            assert!(probe.contains(needle), "tick-probe.c missing {needle}");
        }
        let init = read_anchor(GUEST_INIT);
        let tk = init
            .find("grep -qw tickprobe")
            .expect("tickprobe gate missing");
        let rng = init
            .find("grep -qw rngprobe")
            .expect("rngprobe gate missing");
        let pf = init.find("grep -qw pfprobe").expect("pfprobe gate missing");
        let con = init
            .find("grep -qw conprobe")
            .expect("conprobe gate missing");
        assert!(tk < rng && tk < pf && tk < con, "tickprobe gate not first");
        let pb = read_anchor(POST_BUILD);
        assert!(
            pb.contains("tick-probe") && pb.contains("usr/bin"),
            "post-build does not stage tick-probe"
        );
    }

    /// Downstream probes ran to completion past the probe and
    /// the run torn down clean.
    #[test]
    fn downstream_probes_and_teardown() {
        let log = read_anchor(CARRIER_LOG);
        for needle in [
            "veridian-ldd guest: w19 rngprobe end",
            "tx_echo=12052",
            "w21 conprobe done",
        ] {
            assert!(log.contains(needle), "missing {needle}");
        }
        // Ordering: rngprobe end precedes conprobe done.
        assert!(
            at(&log, "w19 rngprobe end") < at(&log, "w21 conprobe done"),
            "probe ordering inverted"
        );
        let last = log.lines().filter(|l| !l.is_empty()).last().unwrap_or("");
        assert!(
            last.contains("teardown via SYS_PROCESS_EXIT"),
            "no clean teardown marker: {last}"
        );
    }

    /// Scope audit: the impl delta touches exactly the five
    /// production files (plus the two mechanical pin re-aims
    /// whose FIXED asserts now name the new model); this review
    /// lane authors zero production bytes of its own.
    #[test]
    fn impl_scope_and_zero_rev_production_bytes() {
        let prod = diff_names(
            "b738f8dc5",
            "f0dd1563e",
            &["kernel/src", "shared", "init", "vmm_smoke/src", "tools"],
        );
        assert!(
            !prod.iter().any(|n| n.starts_with("kernel/src")
                || n.starts_with("shared")
                || n.starts_with("init")),
            "impl touched kernel/src/shared/init: {prod:?}"
        );
        let rev = diff_names(
            "f0dd1563e",
            "40c9f9163", /* heal (integrator, ext-timer union tip): head literal pinned at the rev-w24-guest-tick lane tip -- HEAD drifts past the merge */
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
            "kernel/logs/rev-w24-guest-tick/evidence-slices.log",
            "kernel/logs/rev-w24-guest-tick/source-audit.log",
            "kernel/logs/rev-w24-guest-tick/suite-failed-diff.txt",
            SIDECAR,
            LANE_DOC,
            LANE_SIDECAR,
            CARRIER_LOG,
            CARRIER_CMD,
            IMPL_PIN,
            TICKPROBE_C,
        ] {
            assert!(
                repo_root().join(path).exists(),
                "missing deliverable {path}"
            );
        }
        let lib = read_anchor(LIB_RS);
        assert!(lib.contains("\"r_rev_w24_guest_tick\""));
        assert!(lib.contains("| w24-guest-tick-rev |"));
        let tracker = read_anchor(TRACKER);
        assert!(tracker.contains("| w24-guest-tick-rev |"));
        assert!(tracker.contains("| w24-guest-tick |"));
        let gi = read_anchor(GITIGNORE);
        assert!(
            gi.contains("!kernel/logs/rev-w24-guest-tick/"),
            ".gitignore missing rev log negation"
        );
        assert!(successor_admits("pub mod r_rev_w24_guest_tick;"));
        assert!(successor_admits("| w24-guest-tick-rev |"));
        assert!(read_anchor(SELF_RS).is_ascii(), "pin file US-ASCII");
        assert!(read_anchor(REVIEW_DOC).is_ascii(), "review doc US-ASCII");
        assert!(read_anchor(SIDECAR).is_ascii(), "rev sidecar US-ASCII");
    }

    // --- B. defect pins: assert the FIXED state, expected-red
    //        until a corr lane heals the impl surfaces ---

    /// F-W24GT-REV-1 (m): the doc's real-fire bullet claims the
    /// deliveries land "6-to-7000+ log lines (hundreds-to-
    /// thousands of VM exits) after their arm, versus ~1 exit
    /// under the removed anchor". Re-derived: the printed set
    /// is `w23_inj_trace`'s shared 64-line budget spent on the
    /// run's first 59 due commits; the arm-to-print distance
    /// distribution is min=6/median=6/p90=184/max=7398 log
    /// lines -- identical to the PRE-FIX w24-virtio-rng
    /// carrier's -- and the printed inj lands ~1-2 exits after
    /// its arm on both models (the adjacency is the commit
    /// door's shape, not the expiry distance). FIXED: the doc
    /// names the measured shape and the real discriminator
    /// (real-time ordering via tickprobe + the semantic pin),
    /// dropping the exit-distance framing.
    #[test]
    fn defect_m_w24gt_rev1_delivery_distance_mischaracterized() {
        // Re-derive the falsification from both committed logs:
        // identical print count and identical line-distance
        // distribution pre- and post-fix.
        for path in [CARRIER_LOG, CONTROL_LOG] {
            let log = read_anchor(path);
            let arms: Vec<usize> = line_hits(&log, "w8 msr w0x6e0");
            let inj_lines = log_lines(&log, "w23 inj src=due vec=0x0xec");
            assert_eq!(inj_lines.len(), 59, "{path} due-print count drifted");
            // Line-number index: newline byte offsets, one pass.
            let mut nl: Vec<usize> = log
                .bytes()
                .enumerate()
                .filter(|(_, b)| *b == b'\n')
                .map(|(i, _)| i)
                .collect();
            nl.push(usize::MAX);
            let base = log.as_ptr() as usize;
            let mut gaps: Vec<usize> = inj_lines
                .iter()
                .map(|l| {
                    // `l` is a slice of `log`: offset is pointer
                    // subtraction; line number via binary search.
                    let off = l.as_ptr() as usize - base;
                    let line_no = nl.partition_point(|&p| p < off);
                    let prev = arms.partition_point(|&a| a < line_no);
                    line_no - arms[prev - 1]
                })
                .collect();
            gaps.sort_unstable();
            assert_eq!(gaps[0], 6, "{path} min gap drifted");
            assert_eq!(gaps[gaps.len() / 2], 6, "{path} median gap drifted");
            assert_eq!(*gaps.last().unwrap(), 7398, "{path} max gap drifted");
        }
        // The FIXED surface: the doc no longer attributes the
        // gap to "hundreds-to-thousands of VM exits" versus the
        // anchor's ~1 -- the metric is a print-budget artifact
        // identical on both carriers.
        let doc = read_anchor(LANE_DOC);
        assert!(
            !doc.contains("hundreds-to-thousands of VM exits"),
            "lane doc still claims the exit-distance contrast the \
             committed logs disprove (identical distribution on \
             the pre-fix w24-virtio-rng carrier)"
        );
    }

    /// F-W24GT-REV-2 (n): "all at the same
    /// rip=0xffffffff813d17a0 arm site" -- committed bytes carry
    /// 25,310 arms at that rip plus exactly five at
    /// rip=0xffffffff812d391d (the run's first five arms, the
    /// earliest clockevent programs through a second WRMSR
    /// door). FIXED: the doc names the second door (or drops
    /// "all").
    #[test]
    fn defect_n_w24gt_rev2_single_rip_overstatement() {
        let log = read_anchor(CARRIER_LOG);
        let at_main = log_lines(&log, "VM-exit reason=0x20 qual=0x0 rip=0xffffffff813d17a0");
        let at_alt = log_lines(&log, "VM-exit reason=0x20 qual=0x0 rip=0xffffffff812d391d");
        assert_eq!(at_main.len(), 25_310, "main-door arm census drifted");
        assert_eq!(at_alt.len(), 5, "second-door arm census drifted");
        assert_eq!(
            at_main.len() + at_alt.len(),
            25_315,
            "the two doors must cover every arm"
        );
        let doc = read_anchor(LANE_DOC);
        assert!(
            doc.contains("0xffffffff812d391d") || !doc.contains("all at the same"),
            "lane doc still claims all arms at one rip -- five \
             arms came through rip=0xffffffff812d391d"
        );
    }

    /// F-W24GT-REV-3 (n): `apolls=0` glossed as "deadlines
    /// delivered before their ~1 s grace" -- but the census
    /// trio `apolls=0 wake=0 wake_deliveries=0` says the park
    /// loop never observed an armed deadline at all this run
    /// (armed waits resolved through the serviced-exit `due`
    /// door). The counter cannot measure delivery-vs-grace.
    /// FIXED: the doc names the unexercised armed-park path.
    #[test]
    fn defect_n_w24gt_rev3_apolls_overread() {
        let log = read_anchor(CARRIER_LOG);
        let done = last_census(&log, "w23 done:");
        assert_eq!(census_field_u64(done, "apolls"), Some(0));
        assert_eq!(census_field_u64(done, "wake"), Some(0));
        let w15 = last_census(&log, "w15 done: halt_entries");
        assert_eq!(census_field_u64(w15, "wake_deliveries"), Some(0));
        let doc = read_anchor(LANE_DOC);
        assert!(
            !doc.contains("deadlines delivered before their ~1 s grace"),
            "lane doc still over-reads apolls=0 as deliveries \
             beating the armed-park grace -- the park loop never \
             observed an armed deadline this run"
        );
    }

    /// F-W24GT-REV-4 (n): the impl delta authored a fresh
    /// em-dash in `r_w10_guest_tick.rs` ("the w24 root-cause <em-dash>
    /// see docs/tracku/W24_GUEST_TICK.)") and re-wrapped one
    /// into `consumer.rs` ("// TSC-deadline <em-dash> one-shot
    /// comparator on the"). Captured carrier .log bytes are
    /// exempt; lane-authored surfaces are not. FIXED: `--` in
    /// both spans.
    #[test]
    fn defect_n_w24gt_rev4_authored_emdash() {
        let w10 = read_anchor(W10_PIN);
        assert!(
            !w10.contains("root-cause \u{2014}"),
            "w10 pin still carries the authored em-dash"
        );
        let consumer = read_anchor(CONSUMER_RS);
        assert!(
            !consumer.contains("TSC-deadline \u{2014} one-shot comparator on the\n"),
            "consumer.rs still carries the authored em-dash"
        );
    }
}
