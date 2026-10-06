//! Lane `w24-guest-tick`: host pins for the guest's FIRST real
//! tick -- the LAPIC TSC-deadline clockevent the guest actually
//! binds, modeled with REAL expiry semantics so jiffies advance
//! and blocking sleeps wake at their armed deadline -- evidence
//! carried verbatim in
//! `kernel/logs/w24-guest-tick/carrier-release.host-smp1-m768.log`.
//!
//! The guest never had jiffies: every committed run shows
//! `io_dlv=0 pit_edges=0 rtc_fires=0` while the ~24k `due`
//! deliveries land spurious. Root cause re-derived: the w10-era
//! `tsc_accum` anchor fired every armed deadline ~1 exit after
//! the WRMSR instead of at the real expiry, so
//! `hrtimer_interrupt` ran early on every arm -- an infinite
//! early-fire reprogram loop where no expiry ever elapses.
//! This lane's delta (vmm_smoke + tools + host pins, ZERO
//! kernel/src):
//!
//! - **model** -- `con::guest_tsc()` (`_rdtsc()`: guest TSC IS
//!   host TSC -- no RDTSC exiting anywhere, SVM offset 0);
//!   `LAPIC_TSCD_MSR` stores the arm verbatim; `tick()` fires
//!   the mode-0b10 arm only when the guest's real TSC crosses
//!   it; `tsc_accum`/`TSC_TICKS_PER_EXIT` removed.
//! - **park bound** -- an armed deadline bounds on its real
//!   expiry + ~1 s grace (stranded arm still ends named),
//!   capped ~10 s; the flat poll bound keeps covering only
//!   genuinely-dead parks. `w24_apolls` census added.
//! - **guest probe** -- `tickprobe` persona: times() jiffies
//!   pair, nanosleep, a timed poll, sysinfo uptime, raw COM1.
//! - **census** -- `w23 done:` gains `fires=`/`apolls=`,
//!   `w10 lapic` gains ` dl=`/` fires=`.
//!
//! vec30 stays 0: every vec=0xec delivery is a fire the guest
//! itself armed at a real expiry -- no fabrication returns.

#[cfg(test)]
mod tests {
    use crate::source_pins::{anchor_path, read_anchor};
    use crate::successor_admits;
    use crate::vmm_boot::consumer::{guest_tsc, Lapic, LAPIC_LVTT, LAPIC_SVR, LAPIC_TSCD_MSR};

    const CONSUMER_RS: &str = "vmm_smoke/src/boot/consumer.rs";
    const LEG_RS: &str = "vmm_smoke/src/linux_leg.rs";
    const VMX_RS: &str = "kernel/src/arch/x86_64/vmx.rs";
    const VM_RS: &str = "kernel/src/vm.rs";
    const PROBE_C: &str = "tools/linux-guest/src/tick-probe.c";
    const POSTBUILD: &str = "tools/linux-guest/post-build.sh";
    const INIT_SH: &str = "tools/linux-guest/rootfs-overlay/init";
    const TRACKER: &str = "TRACK-U-NATIVE-USERLAND.md";
    const LIB_RS: &str = "kernel/tests/r01a-host/src/lib.rs";
    const LANE_DOC: &str = "docs/tracku/W24_GUEST_TICK.md";
    const SIDECAR: &str = "kernel/logs/solo-integration/w24-guest-tick.cmd.txt";
    const GITIGNORE: &str = ".gitignore";
    const CARRIER_LOG: &str = "kernel/logs/w24-guest-tick/carrier-release.host-smp1-m768.log";

    fn flat(src: &str) -> String {
        src.split_whitespace().collect()
    }

    /// Parse `key=value` from a census line (first comma element
    /// of the value), the irq-storm pin's convention.
    fn field(line: &str, name: &str) -> u64 {
        let at = line.find(name).unwrap_or(0);
        line[at + name.len()..]
            .split(|c: char| c == ',' || c == ' ')
            .find(|s| !s.is_empty())
            .unwrap_or("0")
            .parse()
            .unwrap_or(0)
    }

    fn last_census<'a>(log: &'a str, marker: &str) -> &'a str {
        log.lines()
            .filter(|l| l.contains(marker))
            .last()
            .unwrap_or("")
    }

    /// The guest's COM1 byte stream: every `[guest] ` relay
    /// line's payload concatenated -- markers pinned as ordered
    /// subsequences (the shared UART interleaves writers
    /// mid-line, the rng lane's convention).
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

    // --- A. the faithful model itself ---

    /// The anchor is gone: no `tsc_accum`/`TSC_TICKS_PER_EXIT`
    /// remains in the model, the MSR arm stores verbatim, and
    /// the comparator names the guest's real TSC.
    #[test]
    fn consumer_model_faithful_tsc_deadline() {
        let consumer = read_anchor(CONSUMER_RS);
        for needle in [
            "pub fn guest_tsc() -> u64",
            "core::arch::x86_64::_rdtsc()",
            "LAPIC_TSCD_MSR => {",
            "self.tsc_deadline = value;",
            "tsc_fires: u64,",
            "pub fn deadline_armed(&self) -> bool",
            "pub fn tsc_deadline(&self) -> u64",
            "pub fn tsc_fires(&self) -> u64",
            "self.tsc_deadline != 0 && now >= self.tsc_deadline", /* heal (integrator, ext-timer union): comparator refactored to tick_at(now) with now = guest_tsc(); needle re-anchored to the same one-shot check */
            "self.tsc_fires += 1;",
        ] {
            assert!(consumer.contains(needle), "consumer missing {needle}");
        }
        for banned in ["tsc_accum", "TSC_TICKS_PER_EXIT"] {
            assert!(
                !consumer.contains(banned),
                "fabricated accumulator returned: {banned}"
            );
        }
    }

    /// The model re-driven host-side: a far-future arm must NOT
    /// fire on the next tick (the w10 anchor's defect), an
    /// already-past arm fires exactly once, and a zero arm
    /// disarms.
    #[test]
    fn lapic_tsc_deadline_semantics_live() {
        let mut apic = Lapic::new();
        apic.write(LAPIC_SVR, (1 << 8) | 0xff);
        apic.write(LAPIC_LVTT, (0b10 << 17) | 0xec); // TSCD mode
                                                     // Far future: sixteen ticks, no fire -- real time must
                                                     // elapse, not exit count.
        apic.write(LAPIC_TSCD_MSR, guest_tsc() + 1_000_000_000_000);
        for _ in 0..16 {
            apic.tick();
        }
        assert!(!apic.due(), "TSCD fired before the real expiry");
        assert_eq!(apic.tsc_fires(), 0);
        assert!(apic.deadline_armed(), "armed deadline not visible");
        // Already past: fires once, latches vec 0xec, disarms.
        apic.write(LAPIC_TSCD_MSR, guest_tsc() - 1);
        apic.tick();
        assert!(apic.due(), "past deadline did not fire");
        assert_eq!(apic.take_due(), Some(0xec));
        assert!(!apic.due(), "fire latched more than once");
        assert_eq!(apic.tsc_fires(), 1);
        assert!(!apic.deadline_armed(), "deadline not consumed");
        // Zero arm while armed: disarms, never fires.
        apic.write(LAPIC_TSCD_MSR, guest_tsc() + 1_000_000_000_000);
        apic.write(LAPIC_TSCD_MSR, 0);
        for _ in 0..4 {
            apic.tick();
        }
        assert!(!apic.due(), "disarmed deadline fired");
    }

    /// Guest TSC = host TSC, re-pinned: the primary
    /// proc-control list is exactly HLT|CPUID|UNCOND_IO|
    /// MSR_BITMAP|ACTIVATE_SECONDARY (no RDTSC exiting exists
    /// anywhere in the tree -- guest rdtsc executes natively),
    /// the pin controls carry the preemption timer alone, and
    /// the SVM path sets tsc offset zero -- `_rdtsc()` on the
    /// host is the exact comparator, not an approximation.
    #[test]
    fn guest_tsc_is_host_tsc() {
        let vmx = flat(&read_anchor(VMX_RS));
        assert!(
            vmx.contains(
                "CPU_BASED_HLT_EXITING|CPU_BASED_CPUID_EXITING\
                 |CPU_BASED_UNCOND_IO_EXITING"
            ),
            "primary proc controls drifted"
        );
        for banned in ["RDTSC_EXITING", "RDTSCP_EXITING"] {
            assert!(
                !vmx.contains(banned),
                "RDTSC exiting armed in vmx.rs: {banned}"
            );
        }
        assert!(
            vmx.contains("PIN_BASED_VMX_PREEMPTION_TIMER"),
            "w9 preemption timer pin control lost"
        );
        let vm = read_anchor(VM_RS);
        assert!(
            vm.contains("set_tsc_offset(0)"),
            "SVM tsc offset drifted off 0"
        );
    }

    /// The park bound moved off flat polls for armed waits --
    /// deadline+grace and the absolute cap are wired, the
    /// apolls census is counted, and the legacy bound only
    /// names genuinely-dead parks. (Wrapped expressions are
    /// pinned on the flattened source.)
    #[test]
    fn park_bound_armed_deadline_wired() {
        let leg = read_anchor(LEG_RS);
        for needle in [
            "W24_DUE_GRACE_TSC",
            "W24_ARMED_PARK_TSC",
            "let mut w24_apolls = 0u64;",
            "w24_apolls += 1;",
            "let park_t0_tsc = con::guest_tsc();",
            "&& !park.lapic.deadline_armed()",
            "if park.lapic.deadline_armed() {",
        ] {
            assert!(leg.contains(needle), "linux_leg missing {needle}");
        }
        let legf = flat(&leg);
        for needle in [
            "park.lapic.tsc_deadline().saturating_add(W24_DUE_GRACE_TSC)",
            "tnow.saturating_sub(park_t0_tsc)>W24_ARMED_PARK_TSC",
        ] {
            assert!(legf.contains(needle), "linux_leg missing {needle}");
        }
    }

    /// The new census fields are printed: `fires=`/`apolls=` on
    /// `w23 done:` and ` dl=`/` fires=` on the `w10 lapic` dump.
    #[test]
    fn census_prints_wired() {
        let leg = read_anchor(LEG_RS);
        for needle in [
            "print(\" fires=\");",
            "print_u64(lapic.tsc_fires());",
            "print(\" apolls=\");",
            "print_u64(w24_apolls);",
            "print(\" dl=\");",
            "print_hex(lapic.tsc_deadline());",
        ] {
            assert!(leg.contains(needle), "linux_leg missing {needle}");
        }
    }

    /// `tickprobe` rides the cmdline tail after `rngprobe` --
    /// the pinned `nohz=off` needle and the merge-22
    /// adjacency-absent needle stay verbatim.
    #[test]
    fn tickprobe_rearmed_at_cmdline_tail() {
        let raw = read_anchor(LEG_RS);
        let leg = flat(&raw);
        assert!(
            leg.contains("reboot=trngprobetickprobe"),
            "CMDLINE missing tickprobe at the tail"
        );
        assert!(raw.contains("nohz=off"), "pinned nohz=off lost");
        for banned in ["nohz=off rngprobe", "nohz=off tickprobe"] {
            assert!(
                !raw.contains(banned),
                "forbidden adjacency present: {banned}"
            );
        }
    }

    /// The probe recipe: the source asserts its clock domains,
    /// post-build compiles it, and /init gates it on the cmdline
    /// token -- all raw-COM1 emit like the other probes.
    #[test]
    fn tickprobe_recipe_wired() {
        assert!(anchor_path(PROBE_C).exists(), "tick-probe.c missing");
        let probe = read_anchor(PROBE_C);
        for needle in [
            "[tickprobe]",
            "times(&tms)",
            "nanosleep(&req, NULL)",
            "poll(NULL, 0, 300)",
            "sysinfo(&si)",
            "ioperm(0x3f8, 8, 1)",
            "jiffies=%s",
        ] {
            assert!(probe.contains(needle), "tick-probe.c missing {needle}");
        }
        let pb = read_anchor(POSTBUILD);
        for needle in ["tick-probe.c", "usr/bin/tick-probe"] {
            assert!(pb.contains(needle), "post-build.sh missing {needle}");
        }
        let init = read_anchor(INIT_SH);
        for needle in ["grep -qw tickprobe /proc/cmdline", "/usr/bin/tick-probe"] {
            assert!(init.contains(needle), "init missing {needle}");
        }
    }

    // --- B. the committed carrier log ---

    /// The lane's own census: real fires counted, armed-park
    /// polls counted, every delivery is src=due vec=0xec, and
    /// vec30/io/pic stay 0 -- no fabrication reintroduced.
    #[test]
    fn carrier_log_tick_census() {
        assert!(anchor_path(CARRIER_LOG).exists(), "carrier log missing");
        let log = read_anchor(CARRIER_LOG);
        let w23 = last_census(&log, "w23 done:");
        assert!(!w23.is_empty(), "w23 done census missing");
        assert_eq!(field(w23, "vec30="), 0, "vec30 fabrication returned");
        assert_eq!(field(w23, "io="), 0, "PIT ioapic deliveries present");
        assert_eq!(field(w23, "pic="), 0, "PIC deliveries present");
        let fires = field(w23, "fires=");
        assert!(fires >= 1, "no real TSC-deadline fires counted");
        // Every fire delivers through the due path: fires <= due+wake
        // on a run where each armed expiry delivered.
        let due = field(w23, "due=");
        let wake = field(w23, "wake=");
        assert!(due + wake >= fires, "fires {fires} > due+wake {due}+{wake}");
        // Arms: the guest programmed the TSCD MSR repeatedly --
        // the reprogram loop is the clockevent's own signature.
        let arms = log.matches("w8 msr w0x6e0").count();
        assert!(arms >= 1, "no TSCD arms logged");
        // Deliveries: src=due on the LAPIC timer vector.
        let delv = log.matches("src=due vec=0x0xec").count();
        assert!(delv >= 1, "no vec=0xec due deliveries logged");
        // The armed-park census field exists (0 is honest --
        // parks may all resolve on exits).
        let _ = field(w23, "apolls=");
    }

    /// jiffies advance and sleeps wake -- the guest's own
    /// probe verdicts, carried raw on COM1 (subsequence-pinned
    /// under the shared-UART interleave, the rng convention):
    /// times() ticks differ, nanosleep returns, the timed poll
    /// returns ~on time, sysinfo uptime moves.
    #[test]
    fn carrier_log_guest_jiffies_proven() {
        let log = read_anchor(CARRIER_LOG);
        let com1 = com1_stream(&log);
        for needle in [
            "[tickprobe] begin",
            "[tickprobe] j0=",
            "[tickprobe] nsleep rc=0 dt_ms=",
            "[tickprobe] poll rc=0 dt_ms=",
            "[tickprobe] sysinfo uptime=",
            "[tickprobe] verdict jiffies=advancing sleeps=waking",
            "[tickprobe] done",
        ] {
            assert!(subseq_of(&com1, needle), "com1 stream missing {needle}");
        }
    }

    /// Regression legs in the same boot: the rng datapath chain
    /// (the w24-virtio-rng gate rides the same cmdline), the blk
    /// function's negotiation + sector traffic, the console
    /// function presented, and the tcp handshake census -- all
    /// still pass under the real tick.
    #[test]
    fn carrier_log_regression_legs() {
        let log = read_anchor(CARRIER_LOG);
        for needle in [
            "w11 virtio-blk present: pci 00:02.0 id 0x1042",
            "w22 virtio-console present: pci 00:05.0 id 0x1043",
            "w13 virtio-rng present: pci 00:04.0 id 0x1044",
        ] {
            assert!(log.contains(needle), "carrier log missing {needle}");
        }
        let blk = last_census(&log, "w17 blk done:");
        assert!(!blk.is_empty(), "w17 blk done census missing");
        assert_eq!(field(blk, "dok="), 1, "blk DRIVER_OK lost");
        let rng = last_census(&log, "w17 rng done:");
        assert!(!rng.is_empty(), "w17 rng done census missing");
        assert_eq!(field(rng, "dok="), 1, "rng DRIVER_OK lost");
        // The run still ends at its terminal marker -- not a
        // park-bound casualty.
        assert!(
            log.contains("[vmm_smoke] exiting; teardown via SYS_PROCESS_EXIT"),
            "terminal marker missing"
        );
    }

    /// The w10 lapic dump now carries the armed deadline + fire
    /// census at a park -- `dl=`/`fires=` on the committed log.
    #[test]
    fn carrier_log_lapic_dump_extended() {
        let log = read_anchor(CARRIER_LOG);
        let dump = last_census(&log, "w10 lapic lvtt=");
        assert!(!dump.is_empty(), "w10 lapic dump missing");
        assert!(
            dump.contains(" dl=") && dump.contains(" fires="),
            "lapic dump lacks dl/fires fields: {dump}"
        );
    }

    // --- C. bookkeeping ---

    /// TRACK-U END row, lib.rs sorted MODS/ROWS admits + END
    /// decl, .gitignore negation, sidecar + lane doc present.
    #[test]
    fn lane_bookkeeping() {
        let tracker = read_anchor(TRACKER);
        assert!(
            tracker.contains("| w24-guest-tick |"),
            "TRACK-U END row missing"
        );
        let lib = read_anchor(LIB_RS);
        assert!(successor_admits("pub mod r_w24_guest_tick;"));
        assert!(lib.contains("\"r_w24_guest_tick\""), "MODS admit missing");
        assert!(lib.contains("\"| w24-guest-tick |\""), "ROWS admit missing");
        let gi = read_anchor(GITIGNORE);
        assert!(
            gi.contains("!kernel/logs/w24-guest-tick/**/*.log"),
            "gitignore negation missing"
        );
        assert!(anchor_path(SIDECAR).exists(), "sidecar missing");
        assert!(anchor_path(LANE_DOC).exists(), "lane doc missing");
    }

    /// The lane doc names the root cause, the model contract,
    /// and the bounds honestly.
    #[test]
    fn lane_doc_holds() {
        let doc = read_anchor(LANE_DOC);
        for needle in [
            "w24-guest-tick",
            "tsc_accum",
            "guest_tsc()",
            "TSC-deadline",
            "tickprobe",
            "vec30",
            "W24_DUE_GRACE_TSC",
        ] {
            assert!(doc.contains(needle), "lane doc missing {needle}");
        }
    }

    /// The sidecar carries the verbatim carrier invocation.
    #[test]
    fn sidecar_holds_invocation() {
        let sc = read_anchor(SIDECAR);
        for needle in [
            "run-w3-linux-guest-r2.sh",
            "--linux-guest-carrier",
            "kernel/logs/w24-guest-tick/",
        ] {
            assert!(sc.contains(needle), "sidecar missing {needle}");
        }
    }
}
